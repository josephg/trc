//! Closures and calls of values. A closure's body is compiled where it stands, into a `Body` of its own that shares the
//! inference table with the enclosing fn. What it captures, and how, is read off the finished IR; only then is the
//! closure value built. See docs/design/closures.md.
use super::*;

/// A closure of the fn being checked. Its types may still be inferred.
pub struct PClo { pub id: u32, pub kind: u8, pub params: Ty, pub ret: Ty, pub caps: Vec<Ty>, pub tok: u32, pub body: Body }
/// How a place is used, strongest last.
const COPYREF: u8 = 0; // through a reference, which itself is only read
const READ: u8 = 1;
const WRITE: u8 = 2;
const MOVE_: u8 = 3;
/// Notes taken while the body of a closure is compiled.
#[derive(Default)]
pub struct Notes {
    /// Accesses to variables of enclosing bodies: (instruction with the variable's address, variable).
    roots: Vec<(u32, u32)>,
    /// Addresses taken: (instruction, use, type of the place).
    bor: Vec<(u32, u8, Ty)>,
    /// Reads that move nothing, whatever the type.
    peeks: Vec<u32>,
}
/// Step from a captured variable to a place in it. `off`: constant offset in the parent before the step.
#[derive(Clone, Copy, PartialEq)]
enum Step { Var(u32), Field(u32, Ty), Deref(Ty), Elem }
#[derive(Clone, Copy, PartialEq)]
struct Node { par: u32, off: u32, step: Step }
/// `size` bytes at `off` in node `node`, which has no dereference on its way.
#[derive(Clone, Copy, PartialEq)]
struct Place { node: u32, off: u32, size: u64, ty: Ty }
struct Use { acc: u32, at: Place, mode: u8 }
#[derive(Clone, Copy)]
struct Item { var: u32, at: Option<Place>, mode: u8 }
const INF: u64 = 1 << 40;

impl Fx<'_> {
    // ------------------------------------------------------------ callable types
    pub(super) fn clo_of(&self, t: Ty) -> &PClo {
        let Tk::Closure(c, _) = self.g.tys[t as usize] else { unreachable!() };
        let i = self.pclos.partition_point(|x| x.id < c);
        &self.pclos[i]
    }
    fn elems(&self, t: Ty) -> Vec<Ty> { let t = self.sh(t); let Lt::Tuple(s, n) = self.lk(t) else { unreachable!() }; (0..n).map(|i| self.telem(t, s, i)).collect() }
    /// The signature of a fn item type.
    fn fn_sig(&mut self, f: u32, a: Ty) -> (Ty, Ty) {
        let l = self.elems(a);
        let gv = self.ltl.len() as u32;
        self.ltl.extend(l);
        let f = self.g.fns[f as usize];
        let l: Vec<Ty> = (0..f.nparams).map(|i| { let t = self.g.tylist[(f.params + i) as usize]; self.inst(t, gv) }).collect();
        (self.tuple(&l), self.inst(f.ret, gv))
    }
    /// `G::callable` with inference variables and parameters.
    pub(super) fn callable(&mut self, t: Ty) -> Option<(u8, Ty, Ty)> {
        let t = self.sh(t);
        if mods(t) != 0 {
            let (k, i) = self.g.deref(t);
            let (c, p, r) = self.callable(i)?;
            return match k { REF if c == 3 => Some((3, p, r)), MUTREF if c >= 2 => Some((2, p, r)), _ => None };
        }
        if self.is_param(t) {
            for tr in [FN, FNMUT, FNONCE] {
                let Some(i) = self.env.iter().position(|b| b.tr == tr && self.pair(b.args).0 == t) else { continue };
                let a = self.env[i].args;
                return Some(((tr - FNONCE) as u8 + 1, self.pair(a).1, self.proj(OUTPUT, a, self.p)));
            }
            return None;
        }
        match self.lk(t) {
            Lt::FnPtr(l) => { let mut l = self.elems(l); let r = l.pop().unwrap(); Some((3, self.tuple(&l), r)) }
            Lt::FnDef(f, a) => { let (p, r) = self.fn_sig(f, a); Some((3, p, r)) }
            Lt::Link(_) if t & LOCAL == 0 && matches!(self.g.tys[t as usize], Tk::Closure(..)) => { let c = self.clo_of(t); Some((c.kind, c.params, c.ret)) }
            _ => None,
        }
    }
    #[inline(never)]
    pub(super) fn fn_sel(&mut self, tr: u32, me: Ty, args: Ty) -> Pick {
        let mut x = me;
        while mods(x) != 0 { x = self.deref_ty(x).1; }
        if self.is_var(x) { return Pick::Maybe; }
        let want = self.pair(args).1;
        match self.callable(me) { Some((k, p, _)) if k as u32 > tr - FNONCE && self.same(p, want) != 0 => Pick::Builtin, _ => Pick::No }
    }
    /// The signature that is expected of a closure where `want` is: from a fn pointer type, or from the bounds on a type not known yet.
    fn expected_sig(&mut self, want: Ty) -> (Option<Ty>, Option<Ty>) {
        if want == NONE { return (None, None); }
        let w = self.sh(want);
        if let Lt::FnPtr(l) = self.lk_any(w) { let mut l = self.elems(l); let r = l.pop(); return (Some(self.tuple(&l)), r); }
        if !self.is_var(w) { return (None, None); }
        let mut todo: Vec<Bound> = self.pending.iter().map(|o| Bound { tr: o.tr, args: o.args }).collect();
        let (mut ps, mut ret) = (None, None);
        let mut i = 0;
        while i < todo.len() {
            let b = todo[i];
            i += 1;
            if b.tr & BIND != 0 {
                if b.tr != BIND | OUTPUT { continue; }
                let (a, r) = self.pair(b.args);
                let (f, p) = self.pair(a);
                if self.sh(f) == w { ps = Some(p); ret = Some(r); break; }
                continue;
            }
            if self.trself(b.tr, b.args) != w { continue; }
            if b.tr.wrapping_sub(FNONCE) <= FN - FNONCE { if ps.is_none() { ps = Some(self.pair(b.args).1); } continue; }
            if b.tr < NBT || i > 1000 { continue; }
            let t = self.g.traits[b.tr as usize];
            if t.ns == 0 { continue; }
            let l = if t.np == 1 { vec![b.args] } else { self.elems(b.args) };
            let gv = self.ltl.len() as u32;
            self.ltl.extend(l);
            for s in self.g.bounds.slice(t.b0 as usize, t.ns as usize) { let args = self.inst(s.args, gv); todo.push(Bound { tr: s.tr, args }); }
        }
        (ps, ret)
    }

    // ------------------------------------------------------------ fn values
    /// Fn `f` used as a value: its type arguments are at `ltl[gv..]`.
    pub(super) fn fn_value(&mut self, f: usize, gv: u32, tk: u32) -> E {
        let fun = self.g.fns[f];
        if fun.body == 0 && fun.tr == 0 { fail(tk, "unsupported: extern fn as a value"); }
        if fun.tr != 0 || fun.nb != 0 { self.oblige_call(f, gv); }
        let l: Vec<Ty> = (gv..gv + fun.np as u32).map(|i| self.norm(self.ltl[i as usize], false)).collect();
        if f as u32 == FCLONE {
            // It has no code: `|x| x.clone()`.
            let (t, u) = (l[0], self.g.ptr_to(l[0], REF));
            return self.closure_with(tk, false, &[u], t, ND, |s, v| { let e = s.pre(E { ty: u, v: v[0] }); let a = s.args.len(); s.push_arg(e); s.clone_(a, t) });
        }
        let a = self.tuple(&l);
        E { ty: self.mkfndef(f as u32, a), v: Unit }
    }
    /// A tuple struct or variant as a fn: `|a, b| x(a, b)`.
    pub(super) fn ctor_value(&mut self, x: Def, ty: Ty, fields: u32, n: u32, tk: u32) -> E {
        let ty = self.sh(ty);
        let ps: Vec<Ty> = (0..n).map(|i| { let f = self.g.fields[(fields + i) as usize].ty; let gv = self.app_args(ty); self.inst(f, gv) }).collect();
        let p2 = ps.clone();
        self.closure_with(tk, false, &ps, ty, ND, |s, v| {
            let (ds, r) = s.aggdst(ty, s.rdst);
            s.tag(x, ds);
            for i in 0..n { let (_, p, off) = s.fplace(ty, ds.p, ds.off, fields + i); s.put(Dst { p, off }, E { ty: p2[i as usize], v: v[i as usize] }); }
            E { ty, v: r }
        })
    }
    /// Is a value of this type a fn item, or a closure that captures nothing?
    pub(super) fn is_code(&self, t: Ty) -> bool {
        let t = self.sh(t);
        match self.lk_any(t) { Lt::FnDef(..) => true, Lt::Link(_) => t & LOCAL == 0 && mods(t) == 0 && matches!(self.g.tys[t as usize], Tk::Closure(..)) && self.clo_of(t).caps.is_empty(), _ => false }
    }
    /// Makes a fn pointer of a fn item or a closure without captures.
    fn reify(&mut self, e: E) -> E {
        let (_, p, r) = self.callable(e.ty).unwrap();
        let mut l = self.elems(p); l.push(r);
        let l = self.tuple(&l);
        E { ty: self.mkfnptr(l), v: S(self.raw(op::FNADDR, 0, t::USIZE, 0, self.sh(e.ty))) }
    }
    /// Where values of different fn types may meet, as in the arms of an `if`: pointers from the first on.
    #[inline(never)]
    pub(super) fn decay(&mut self, e: E) -> E { if self.is_code(e.ty) { self.reify(e) } else { e } }
    /// `e`, of type `f`, does not have type `w`: is it a fn item or closure for a fn pointer?
    #[cold]
    pub(super) fn coerce_fn(&mut self, e: E, w: Ty, f: Ty) -> E {
        if let Lt::FnPtr(_) = self.lk_any(w) { if self.is_code(f) { let r = self.reify(e); self.must(w, r.ty); return E { ty: w, v: r.v }; } }
        self.must(w, f);
        e
    }
    /// Casts that only fn pointers, and types not known yet, allow.
    #[cold]
    pub(super) fn cast_fn(&mut self, e: E, from: Ty, to: Ty) -> E {
        if self.is_var(from) && is_int(to) { let e = self.force(e, 3); let a = self.s(e); return E { ty: to, v: S(self.e1(op::CAST, to, a, from)) }; }
        if let Lt::FnPtr(_) = self.lk_any(to) { return self.coerce(e, to); }
        let e = self.decay(e);
        if let (Lt::FnPtr(_), S(r)) = (self.lk_any(e.ty), e.v) { if is_int(to) { return E { ty: to, v: S(self.e1(op::CAST, to, r, t::USIZE)) }; } if mods(to) != 0 && self.g.deref(to).0 >= CPTR && self.cls(to) == Cls::Scalar { return E { ty: to, v: S(r) }; } }
        self.bad_cast(from, to)
    }
    /// Calls the value `e`; the cursor is at `(`.
    #[inline(never)]
    pub(super) fn call_val(&mut self, e: E) -> E {
        let tk = self.p;
        let mut e = self.autoderef(e);
        if self.learn(e.ty) { e = self.autoderef(e); }
        let ty = self.sh(e.ty);
        if ty == t::NEVER { self.group_skip(); return e; }
        if self.is_var(ty) { fail(tk, "type annotations needed"); }
        if self.cmode { fail(tk, "calls are not allowed in constants"); }
        let base = self.args.len();
        if let Lt::FnDef(f, a) = self.lk_any(ty) { let gv = self.ltl.len() as u32; let l = self.elems(a); self.ltl.extend(l); return self.call(f as usize, base, 0, ND, gv, NONE); }
        let Some((kind, ps, ret)) = self.callable(ty) else { fail(tk, format!("expected function, found `{}`", self.tn(ty))) };
        let f = if let Lt::FnPtr(_) = self.lk_any(ty) { let e = self.rv(e); self.push_arg(e); FPTR } else {
            let S(p) = self.addr_of(e) else { unreachable!() };
            self.note(p, match kind { 3 => READ, 2 => WRITE, _ => MOVE_ }, ty);
            let t0 = self.pos(); self.args.push((p, t0));
            FCALL
        };
        let ns = std::mem::replace(&mut self.nostruct, false);
        let end = self.p + (self.t() >> 6);
        self.p += 1;
        let ps = self.elems(ps);
        self.args_from(&ps);
        if self.p != end { self.err(format!("this function takes {} arguments", ps.len())); }
        self.p += 1;
        self.nostruct = ns;
        if !self.pending.is_empty() { self.poll(false); self.learn(ret); }
        let ret = self.sh(ret);
        let a = self.b.gargs.len() as u32;
        self.b.gargs.push(ty);
        self.b.gcalls.push((f, a, 1));
        self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ret, base, ND, true)
    }

    // ------------------------------------------------------------ arguments
    /// Is the cursor at an expression that may be a closure and must know what is expected of it? Also a block that ends in one.
    #[inline]
    pub(super) fn has_clo(&self) -> bool { self.t() & 63 == k::LC || self.at_clo() }
    #[inline]
    pub(super) fn at_clo(&self) -> bool { let t = self.t(); if t & 63 == k::LP { return self.at_clo_in(self.p); } t == k::OR || t == k::OROR || t == kw(s::MOVE) }
    /// The same for the token at `q`, in any number of parentheses.
    #[inline(never)]
    fn at_clo_in(&self, mut q: u32) -> bool { while self.g.tok(q) & 63 == k::LP { q += 1; } let t = self.g.tok(q); t == k::OR || t == k::OROR || t == kw(s::MOVE) }
    /// Arguments of a call of `f`, starting with a closure for parameter `i`.
    #[inline(never)]
    pub(super) fn clo_args(&mut self, f: usize, i: u32, gv: u32) {
        // What is asked of the closure says what its parameters are.
        self.oblige_call(f, gv);
        let fun = self.g.fns[f];
        let ps: Vec<Ty> = (i..fun.nparams).map(|i| { let t = self.g.tylist[(fun.params + i) as usize]; self.inst(t, gv) }).collect();
        self.args_from(&ps);
    }
    /// Evaluates arguments up to the `)`.
    fn args_from(&mut self, ps: &[Ty]) {
        for (i, &pt) in ps.iter().enumerate() {
            if self.t() == k::RP { self.err("this function takes more arguments"); }
            if self.at_clo() && i + 1 < ps.len() && self.sig_open(pt) {
                // rustc looks at closures after all other arguments, which may settle what it is told of their types.
                let at = self.arg_starts(ps.len() - i);
                if at.len() == ps.len() - i + 1 && at[..at.len() - 1].iter().any(|q| !self.at_clo_in(*q)) { return self.defer(&ps[i..], &at); }
            }
            self.arg(pt);
            if !self.eat(k::COMMA) && self.t() != k::RP { self.err("expected `,` or `)`"); }
        }
    }
    fn sig_open(&mut self, pt: Ty) -> bool {
        let (p, r) = self.expected_sig(pt);
        let open = |s: &Self, t: Option<Ty>| t.is_some_and(|t| s.norm(t, false) & LOCAL != 0);
        open(self, p) || open(self, r)
    }
    /// Where each of the arguments from the cursor on starts, and the `)`. Commas between the bars of a closure or in type arguments
    /// separate nothing.
    fn arg_starts(&self, n: usize) -> Vec<u32> {
        let g = self.g;
        let mut q = self.p;
        let mut l = vec![q];
        let mut due = true;
        loop {
            let t = g.tok(q);
            match t & 63 {
                k::LP | k::LB | k::LC => { q += (t >> 6) + 1; due = false; continue; }
                k::RP | k::EOF => { if l.last() != Some(&q) || l.len() == n + 1 { l.push(q); } l.truncate(n + 1); if l.len() == n + 1 { l[n] = q; } return l; }
                k::COMMA => { l.push(q + 1); due = true; }
                k::OR if due => { q += 1; while g.tok(q) != k::OR { match g.tok(q) & 63 { k::LP | k::LB | k::LC => q += g.tok(q) >> 6, k::RP | k::EOF => break, k::LT => { q = g.skip_angles(q); continue; } _ => {} } q += 1; } }
                k::OROR if due => {}
                k::ARROW => { while g.tok(q) & 63 != k::LC && g.tok(q) & 63 != k::EOF { q += 1; } continue; } // of a closure: a block follows
                k::PATH if matches!(g.tok(q + 1), k::LT | k::SHL) => { q = g.skip_angles(q + 1); due = false; continue; }
                k::LT if due => { q = g.skip_angles(q); due = false; continue; }
                k::KW if t == kw(s::AS) => { q += 1; while matches!(g.tok(q) & 63, k::STAR | k::AND | k::ANDAND | k::LIFE) || g.tok(q) == kw(s::CONST) || g.tok(q) == kw(s::MUT) { q += 1; } while g.tok(q + 1) == k::PATH { q += 2; } if g.tok(q + 1) == k::LT { q = g.skip_angles(q + 1) - 1; } due = false; }
                k::IDENT..=k::BSTR => due = t & 63 == k::KW && !matches!(t >> 6, s::SELF | s::SELFTY | s::TRUE | s::FALSE),
                _ => due = true,
            }
            q += 1;
        }
    }
    /// Checks closures last although they are built in the order written: each argument becomes a piece of code that jumps to the next.
    fn defer(&mut self, ps: &[Ty], at: &[u32]) {
        let n = ps.len();
        let id = self.b.loops.len() as u32;
        let p = self.pos();
        // Some jumps lead back, so what is used in here must live throughout, as in a loop.
        self.b.loops.push(LoopRange { start: p, end: 0, calls: 0 });
        self.loopstack.push(id);
        let lab: Vec<u32> = (0..=n).map(|_| self.label()).collect();
        let mut dead = self.dead;
        self.jmp(lab[0]);
        let base = self.args.len();
        let mut got: Vec<Vec<(Ref, u32)>> = vec![vec![]; n];
        let mut kept: Vec<Ref> = vec![];
        for clo in [false, true] {
            if clo && !self.pending.is_empty() { self.poll(true); }
            for i in 0..n {
                if self.at_clo_in(at[i]) != clo { continue; }
                self.b.labels[lab[i] as usize].refs += 1;
                self.bind(lab[i]);
                self.p = at[i];
                self.arg(ps[i]);
                if !self.eat(k::COMMA) && self.p != at[n] { self.err("expected `,` or `)`"); }
                if self.p != at[i + 1] { self.err("expected `,` or `)`"); }
                // Later code comes earlier in the IR: registers are not kept for it.
                if clo { for j in base..self.args.len() { let (r, _) = self.args[j]; if matches!(rk(r), TMP | LOC) { let d = self.memlocal(t::USIZE); self.store(t::USIZE, d.p, 0, r); kept.push(d.p); self.args[j].0 = d.p; } } }
                got[i] = self.args.split_off(base);
                dead |= self.dead;
                if !self.dead { self.jmp(lab[i + 1]); }
            }
        }
        self.p = at[n];
        self.loopstack.pop();
        self.b.loops[id as usize].end = self.pos();
        self.b.loops[id as usize].calls = self.b.ncalls;
        self.bind(lab[n]);
        for g in got { for (mut r, t) in g { if kept.contains(&r) { r = self.load(t::USIZE, r, 0); } self.args.push((r, t)); } }
        self.dead = dead;
    }

    // ------------------------------------------------------------ closures
    pub(super) fn closure(&mut self, want: Ty, dst: Dst) -> E {
        let tk = self.p;
        let g = self.g;
        let mv = self.eat(kw(s::MOVE));
        let (eps, eret) = self.expected_sig(want);
        let eps = eps.map(|p| self.elems(p));
        let mut pats = vec![];
        let mut tys = vec![];
        if !self.eat(k::OROR) {
            self.want(k::OR, "`|`");
            while !self.eat(k::OR) {
                pats.push(self.p);
                loop { let t = self.t(); match t & 63 { k::COLON | k::COMMA | k::OR => break, k::LP | k::LB | k::LC => { self.group_skip(); } k::PATH if self.at_lt(1) => self.p = g.skip_angles(self.p + 1), k::EOF | k::SEMI | k::RP | k::RC | k::RB | k::OROR => self.err("expected `|`"), _ => self.p += 1 } }
                let e = eps.as_ref().and_then(|l| l.get(tys.len()).copied());
                let t = if self.eat(k::COLON) {
                    let t = if self.eat(kw(s::UNDERSCORE)) { self.newvar(false) } else { self.ty() };
                    if let Some(e) = e { if t & LOCAL != 0 { self.unify(t, e); } }
                    t
                } else { match e { Some(e) => self.sh(e), None => self.newvar(false) } };
                if self.unsized_(t) { self.err("the size of a parameter of a closure must be known"); }
                tys.push(t);
                if !self.eat(k::COMMA) && self.t() != k::OR { self.err("expected `,` or `|`"); }
            }
        }
        let ret = if self.eat(k::ARROW) { let t = if self.eat(kw(s::UNDERSCORE)) { self.newvar(false) } else { self.ty() }; if self.t() & 63 != k::LC { self.err("expected `{`"); } t } else { eret.unwrap_or_else(|| self.newvar(false)) };
        let ptys = tys.clone();
        self.closure_with(tk, mv, &tys, ret, dst, |s, vals| {
            let body = s.p;
            for (i, &q) in pats.iter().enumerate() {
                let q = if g.tok(q) == kw(s::MUT) { q + 1 } else { q };
                let nt = g.tok(q);
                if nt & 63 == k::IDENT && matches!(g.tok(q + 1), k::COLON | k::COMMA | k::OR) && g.patsym.raw_get(nt >> 6) == 0 { s.push_var(nt >> 6, ptys[i], vals[i]); }
                else { s.bind_base = s.undo.len(); s.p = pats[i]; s.pat1(E { ty: ptys[i], v: vals[i] }, 0, 0); if !matches!(s.t() & 63, k::COLON | k::COMMA | k::OR) { s.err("expected `|`"); } }
            }
            s.p = body;
            let d = s.rdst;
            s.expr(ret, d)
        })
    }
    /// A closure whose body `f` compiles, given the places of the parameters.
    fn closure_with(&mut self, tk: u32, mv: bool, tys: &[Ty], ret: Ty, dst: Dst, f: impl FnOnce(&mut Self, &[V]) -> E) -> E {
        use std::mem::{replace, take};
        let g = self.g;
        let mut inner = self.pool.pop().unwrap_or_default();
        inner.clear();
        let outer = replace(&mut self.b, inner);
        let saved = (replace(&mut self.ret, ret), self.rdst, self.gret, take(&mut self.loopstack), take(&mut self.cx), (self.block_start, self.last_call, self.last_side, self.dead, self.nostruct, self.cmode), self.tagc, self.bind_base);
        let up = (self.incl, self.slow, self.vbase, take(&mut self.notes));
        let mark = self.undo.len();
        (self.incl, self.slow, self.vbase) = (true, true, self.vars.len() as u32);
        (self.rdst, self.gret, self.block_start, self.last_call, self.last_side, self.dead, self.cmode, self.tagc) = (ND, NOREF, 0, 0, 0, false, false, (NOREF, 0, NOREF));
        let env = self.newlocal(t::USIZE, 0);
        if self.cls(ret) == Cls::Agg { let l = self.newlocal(t::USIZE, 0); self.b.sret = mk(LOC, l); if !self.is_open(ret) { self.rdst = Dst { p: self.b.sret, off: 0 }; } }
        let mut vals = Vec::with_capacity(tys.len());
        for &ty in tys {
            let v = match self.cls(ty) {
                Cls::Unit => Unit,
                Cls::Scalar => { let l = self.newlocal(ty, 0); self.b.params.push(l); Var(l) }
                Cls::Fat => { let l = self.newlocal(t::USIZE, 0); self.newlocal(t::USIZE, 0); self.b.params.extend([l, l + 1]); Var(l) }
                Cls::Agg if self.is_open(ty) => { let d = self.memlocal(ty); self.b.params.push(ri(d.p) as u32 | PARAMT); L(d.p, 0) }
                Cls::Agg => { let l = self.newlocal(t::USIZE, 0); self.b.params.push(l); L(mk(LOC, l), 0) }
            };
            vals.push(v);
        }
        let e = f(self, &vals);
        if !self.dead { self.ret_(e); }
        if self.is_var(ret) && self.sh(ret) == ret { self.divs.push(ret); }
        self.pop_scope(mark);
        let id = g.clos.extend(&[Clo { tok: tk, caps: 0, ncaps: 0, kind: 0, params: 0, ret: 0, kept: std::ptr::null() }]);
        let l: Vec<Ty> = (0..self.psc.len() as u32).map(|i| t::PARAM0 + i).collect();
        let ty = g.intern(Tk::Closure(id, self.intern_tuple(&l)));
        let (nodes, items, kind) = self.captures(mv, ty);
        if !items.is_empty() { self.b.params.insert(0, env); }
        // `pre` marked the loads of fat pointers for `captures`.
        for i in 0..self.b.insts.len() { let x = self.b.insts[i]; if x.op == op::LOAD && mods(x.ty) != 0 && self.is_fat(x.ty) { self.b.insts[i].ty = t::USIZE; } }
        // Back in the enclosing body.
        let body = replace(&mut self.b, outer);
        (self.ret, self.rdst, self.gret, self.loopstack, self.cx, (self.block_start, self.last_call, self.last_side, self.dead, self.nostruct, self.cmode), self.tagc, self.bind_base) = saved;
        (self.incl, self.slow, self.vbase, self.notes) = up;
        let params = self.tuple(tys);
        let mut caps = Vec::with_capacity(items.len());
        let mut v = Unit;
        if !items.is_empty() {
            let (ds, r) = self.aggdst(ty, dst);
            v = r;
            for (k, it) in items.iter().enumerate() { let t = self.capture(ty, ds, k as u32, it, &nodes); caps.push(t); }
        }
        self.pclos.push(PClo { id, kind, params, ret, caps, tok: tk, body });
        E { ty, v }
    }
    /// `return` in a closure: how the value travels depends on its type, which may have become known only now, or not yet.
    #[inline(never)]
    pub(super) fn clo_ret(&mut self, e: E) {
        let rt = self.sh(self.ret);
        match self.cls(rt) {
            Cls::Agg if self.is_open(rt) => { let d = self.memlocal(rt); self.put(d, e); self.u(d.p); let p = self.b.sret; self.u(p); self.raw(op::RETG, 0, rt, d.p, p); }
            Cls::Agg => { let d = Dst { p: self.b.sret, off: 0 }; self.put(d, e); self.raw(op::RET, 0, 0, NOREF, NOREF); }
            _ => {
                let e = self.rv(e);
                let (a, b) = match e.v { S(a) => (a, NOREF), F(a, b) => (a, b), _ => (NOREF, NOREF) };
                if a != NOREF { self.u(a); } if b != NOREF { self.u(b); }
                self.raw(op::RET, 0, 0, a, b);
            }
        }
        self.dead = true;
    }
    /// Variable `i`, if it is one of an enclosing body or its type was not known when it was declared.
    #[cold]
    pub(super) fn slow_var(&mut self, i: u32) -> E {
        let mut x = self.vars[i as usize];
        if i < self.vbase {
            if x.v == Unit { return E { ty: x.ty, v: Unit }; }
            // Two instructions, whose meaning `captures` decides.
            let r = self.e1(op::FIELD, t::UNIT, mk(LOC, 0), 0);
            let r = self.load(t::USIZE, r, 0);
            self.notes.roots.push((ri(r) as u32, i));
            return E { ty: x.ty, v: L(r, 0) };
        }
        if let Var(l) = x.v { let t = self.norm(x.ty, false); if t & LOCAL == 0 && self.cls(t) == Cls::Agg { let y = &mut self.b.locals[l as usize]; y.ty = t; y.flags |= MEM; x.v = L(mk(ADDR, l), 0); } }
        E { ty: x.ty, v: x.v }
    }
    /// The address `r` of a place of type `ty` was taken, by a reference of kind `m`.
    #[cold]
    pub(super) fn note_ref(&mut self, v: V, m: u32, ty: Ty) { if let S(r) | F(r, _) = v { self.note(r, if m == MUTREF { WRITE } else { READ }, ty); } }
    fn note(&mut self, r: Ref, mode: u8, ty: Ty) { if self.incl && rk(r) == TMP { self.notes.bor.push((ri(r) as u32, mode, ty)); } }
    /// Instruction `r`, or the last one, reads without moving.
    #[cold]
    pub(super) fn peek_at(&mut self, r: Option<Ref>) { let i = match r { Some(r) if rk(r) == TMP => ri(r) as u32, _ => self.pos().wrapping_sub(1) }; self.notes.peeks.push(i); }
    /// Forgets notes on instructions that were dropped.
    #[cold]
    pub(super) fn trim(&mut self, n: u32) { let x = &mut self.notes; x.roots.retain(|r| r.0 < n); x.bor.retain(|r| r.0 < n); x.peeks.retain(|r| *r < n); }

    // ------------------------------------------------------------ captures
    fn size_of(&self, ty: Ty) -> u64 { if ty == NONE { return INF; } let t = self.norm(ty, true); if mods(t) != 0 { return if self.is_fat(t) { 16 } else { 8 }; } if self.conc(t) && !self.unsized_(t) { self.g.layout(t).size as u64 } else { INF } }
    /// Works out from the finished body what it captures, makes its accesses use the captured values, and tells which `Fn` traits it has.
    fn captures(&mut self, mv: bool, clo: Ty) -> (Vec<Node>, Vec<Item>, u8) {
        let notes = std::mem::take(&mut self.notes);
        if notes.roots.is_empty() { return (vec![], vec![], 3); }
        let b = std::mem::take(&mut self.b);
        let n = b.insts.len();
        // For each instruction whose value is an address in a captured variable: node + 1, offset, access.
        let mut im = vec![(0u32, 0u32, 0u32); n];
        let mut lm = vec![(0u32, 0u32, 0u32); b.locals.len()];
        let mut nset = vec![0u8; b.locals.len()];
        for i in &b.insts { if i.op == op::SET { let x = &mut nset[i.a as usize]; *x = x.saturating_add(1); } }
        let mut nodes: Vec<Node> = vec![];
        let mut uses: Vec<Use> = vec![];
        let mut kind = 3;
        let add = |nodes: &mut Vec<Node>, x: Node| nodes.iter().position(|y| *y == x).unwrap_or_else(|| { nodes.push(x); nodes.len() - 1 }) as u32 + 1;
        for (a, &(i, v)) in notes.roots.iter().enumerate() { im[i as usize] = (add(&mut nodes, Node { par: NONE, off: 0, step: Step::Var(v) }), 0, a as u32 + 1); }
        let use_ = |s: &Self, nodes: &[Node], m: (u32, u32, u32), ty: Ty, mode: u8, uses: &mut Vec<Use>| {
            // The part of the place before the first dereference is what matters; behind one, only whether it is written.
            let (mut i, mut hit, mut unique) = (m.0 - 1, None, true);
            loop {
                let x = nodes[i as usize];
                match x.step {
                    Step::Var(_) => break,
                    Step::Deref(t) => { hit = Some((x.par, x.off, t, COPYREF)); unique &= s.g.deref(t).0 == MUTREF; }
                    Step::Elem => if hit.is_none_or(|h| h.3 != COPYREF) { hit = Some((x.par, x.off, NONE, mode)); } else { hit = Some((x.par, x.off, NONE, READ)); },
                    Step::Field(..) => {}
                }
                i = x.par;
            }
            let (node, off, ty, md) = hit.unwrap_or((m.0 - 1, m.1, ty, mode));
            let md = if md == MOVE_ && s.builtin(COPY, ty) != 0 { READ } else { md };
            let k = if md == MOVE_ { 1 } else if mode == WRITE && unique { 2 } else { 3 };
            uses.push(Use { acc: m.2 - 1, at: Place { node, off, size: s.size_of(ty), ty }, mode: md });
            k
        };
        macro_rules! used { ($m:expr, $ty:expr, $mode:expr) => { { let m = $m; let k = use_(self, &nodes, m, $ty, $mode, &mut uses); kind = kind.min(k); } }; }
        let mut peek = vec![false; n];
        for i in &notes.peeks { if (*i as usize) < n { peek[*i as usize] = true; } }
        let mut taken = vec![false; n];
        for x in &notes.bor { taken[x.0 as usize] = true; }
        for i in 0..n {
            let ins = b.insts[i];
            macro_rules! at { ($r:expr) => { { let r = $r; match rk(r) { TMP => im[ri(r)], LOC => lm[ri(r)], _ => (0, 0, 0) } } }; }
            // An address or reference used as a value: what for was noted if a `&` made it.
            macro_rules! val { ($r:expr) => { { let r = $r; let m = at!(r); if m.0 != 0 && !(rk(r) == TMP && taken[ri(r)]) { let md = if let Step::Deref(t) = nodes[m.0 as usize - 1].step { if self.g.deref(t).0 == MUTREF { WRITE } else { READ } } else { READ }; used!(m, NONE, md); } } }; }
            match ins.op {
                op::LOAD => {
                    let m = at!(ins.a);
                    if m.0 == 0 || im[i].0 != 0 { continue; }
                    let ty = if mods(ins.ty) != 0 { ins.ty } else { self.sh(ins.ty) };
                    let m = (m.0, m.1.wrapping_add(ins.b), m.2);
                    // The length that belongs to the address just loaded.
                    if ty == t::USIZE && i != 0 { let q = b.insts[i - 1]; if q.op == op::LOAD && q.a == ins.a && q.b + 8 == ins.b && mods(q.ty) != 0 && self.is_fat(q.ty) { continue; } }
                    if mods(ty) != 0 && self.g.deref(ty).0 <= MUTREF { im[i] = (add(&mut nodes, Node { par: m.0 - 1, off: m.1, step: Step::Deref(ty) }), 0, m.2); if ins.uses == 0 { used!(im[i], NONE, READ); } }
                    else { used!(m, ty, if peek[i] { READ } else { MOVE_ }); }
                }
                op::PADD => { let m = at!(ins.a); if m.0 != 0 { im[i] = (m.0, m.1.wrapping_add(ins.b), m.2); } }
                op::FIELD => { let m = at!(ins.a); if m.0 != 0 { im[i] = (add(&mut nodes, Node { par: m.0 - 1, off: m.1, step: Step::Field(ins.b, ins.ty) }), 0, m.2); } }
                op::ELEM => { let m = at!(ins.a); if m.0 != 0 { im[i] = (add(&mut nodes, Node { par: m.0 - 1, off: m.1, step: Step::Elem }), 0, m.2); } val!(ins.b); }
                op::STORE => { let m = at!(ins.a); if m.0 != 0 { used!((m.0, m.1 + ins.x as u32, m.2), ins.ty, WRITE); } val!(ins.b); }
                op::COPY | op::FILL => {
                    let x = &b.extra[ins.a as usize..ins.a as usize + 4];
                    let m = at!(x[0]);
                    if m.0 != 0 { used!((m.0, m.1 + x[1], m.2), if ins.op == op::COPY { ins.ty } else { NONE }, WRITE); }
                    let m = at!(x[2]);
                    if m.0 == 0 { continue; }
                    if ins.op == op::COPY { used!((m.0, m.1 + x[3], m.2), ins.ty, if peek[i] { READ } else { MOVE_ }); } else if ins.x == 1 { used!(m, ins.ty, READ); } else { val!(x[2]); }
                }
                op::CALL | op::CALLG => { let x = ins.b as usize; let c = (b.extra[x] & !GRET) as usize; if b.extra[x + 1] != NOREF { let m = at!(b.extra[x + 1]); if m.0 != 0 { used!(m, NONE, WRITE); } } for j in 0..c { val!(b.extra[x + 2 + j]); } }
                // Locals that hold an address for good, as patterns make them, stand for it.
                op::SET => { let m = at!(ins.b); if m.0 != 0 && nset[ins.a as usize] == 1 { lm[ins.a as usize] = m; } else { val!(ins.b); } }
                op::RET | op::RETG => { if ins.a != NOREF { val!(ins.a); } if ins.b != NOREF { val!(ins.b); } }
                op::CAST | op::NEG | op::NOT | op::WNEG | op::BRT | op::BRF => val!(ins.a),
                op::MUL..=op::GE | op::CHKIDX | op::CHKLE => { val!(ins.a); val!(ins.b); }
                _ => {}
            }
        }
        for &(i, mode, ty) in &notes.bor { let m = im[i as usize]; if m.0 != 0 { used!(m, ty, mode); } }
        self.b = b;
        // One variable at a time, in the order in which they first occur.
        let mut items: Vec<Item> = vec![];
        let mut of: Vec<u32> = vec![NONE; notes.roots.len()];
        for r in 0..notes.roots.len() {
            let v = notes.roots[r].1;
            if notes.roots[..r].iter().any(|x| x.1 == v) { continue; }
            let accs: Vec<u32> = (r..notes.roots.len()).filter(|a| notes.roots[*a].1 == v).map(|a| a as u32).collect();
            self.items_of(mv, v, &accs, &uses, &nodes, &mut items, &mut of);
        }
        // Rewrite the accesses.
        for (a, &(r, _)) in notes.roots.iter().enumerate() {
            let r = r as usize;
            let Some(it) = items.get(of[a] as usize) else {
                // Not really used.
                (self.b.insts[r - 1].op, self.b.insts[r - 1].b) = (op::PADD, 0);
                (self.b.insts[r].op, self.b.insts[r].b) = (op::PADD, 0);
                continue;
            };
            (self.b.insts[r - 1].ty, self.b.insts[r - 1].b) = (clo, of[a]);
            let Some(p) = it.at else { continue };
            // The captured part stands alone in the closure: steps to it lead nowhere.
            (self.b.insts[r].op, self.b.insts[r].ty) = (op::PADD, 0);
            let mut path = vec![p.node];
            loop { let par = nodes[*path.last().unwrap() as usize].par; if par == NONE { break; } path.push(par); }
            if path.len() == 1 { self.b.insts[r].b = 0u32.wrapping_sub(p.off); continue; }
            for (i, m) in im.iter().enumerate().skip(r + 1) {
                if m.2 != a as u32 + 1 || !path.contains(&(m.0 - 1)) { continue; }
                let x = &mut self.b.insts[i];
                if x.op == op::FIELD { *x = Inst { op: op::PADD, ty: 0, b: if m.0 - 1 == p.node { 0u32.wrapping_sub(p.off) } else { 0 }, ..*x }; }
                else if x.op == op::PADD && m.0 - 1 != p.node { x.b = 0; }
            }
        }
        (nodes, items, kind)
    }
    /// Does place `a` hold all of `b` (2), some of it or the reverse (1), or nothing (0)?
    fn holds(nodes: &[Node], a: Place, b: Place) -> u8 {
        let depth = |mut n: u32| { let mut d = 0; while nodes[n as usize].par != NONE { n = nodes[n as usize].par; d += 1; } d };
        let (mut x, mut y) = ((a.node, a.off, a.size, NONE), (b.node, b.off, b.size, NONE));
        let up = |p: &mut (u32, u32, u64, u32)| { let n = nodes[p.0 as usize]; *p = (n.par, n.off, 0, p.0); };
        let (dx, dy) = (depth(x.0), depth(y.0));
        for _ in dy..dx { up(&mut x); }
        for _ in dx..dy { up(&mut y); }
        while x.0 != y.0 { up(&mut x); up(&mut y); }
        if dx != dy || x.3 == NONE {
            let (xe, ye) = (x.1 as u64 + x.2, y.1 as u64 + y.2);
            if dx <= dy && x.1 <= y.1 && (ye <= xe && (y.3 == NONE || (y.1 as u64) < xe)) { return 2; }
            return ((y.1 as u64) < xe.max(x.1 as u64 + 1) && (x.1 as u64) < ye.max(y.1 as u64 + 1)) as u8;
        }
        0 // different fields
    }
    /// What the closure holds for variable `v`, whose accesses are `accs`: a reference to it, copies of places in it, or both.
    #[allow(clippy::too_many_arguments)]
    fn items_of(&self, mv: bool, v: u32, accs: &[u32], uses: &[Use], nodes: &[Node], items: &mut Vec<Item>, of: &mut [u32]) {
        let us: Vec<&Use> = uses.iter().filter(|u| accs.contains(&u.acc)).collect();
        let most = |m: u8| us.iter().any(|u| u.mode == m);
        let k0 = items.len() as u32;
        let mode = if us.iter().any(|u| u.mode == WRITE) { WRITE } else { READ };
        let root = nodes.iter().position(|n| n.step == Step::Var(v)).unwrap() as u32;
        let whole = Place { node: root, off: 0, size: INF, ty: self.vars[v as usize].ty };
        let all = |items: &mut Vec<Item>, of: &mut [u32], at: Option<Place>, mode: u8| { items.truncate(k0 as usize); items.push(Item { var: v, at, mode }); for a in accs { of[*a as usize] = k0; } };
        if us.is_empty() { return; }
        let moves = most(MOVE_);
        if !mv && !moves && (most(READ) || most(WRITE)) { return all(items, of, None, mode); }
        // The largest place each access uses, or none that holds the others.
        let mut tops: Vec<(u32, Option<Place>)> = vec![];
        for &a in accs {
            let mut l = us.iter().filter(|u| u.acc == a).peekable();
            let Some(f) = l.peek() else { continue };
            let mut top = f.at;
            for u in l.clone() { if Self::holds(nodes, u.at, top) == 2 { top = u.at; } }
            let ok = l.all(|u| Self::holds(nodes, top, u.at) == 2);
            tops.push((a, ok.then_some(top)));
        }
        // By value: the places moved, or all of them; and references that are only followed.
        let mut vals: Vec<Place> = vec![];
        let mut refs: Vec<u32> = vec![];
        for &(a, top) in &tops {
            let own = mv || us.iter().any(|u| u.acc == a && u.mode == MOVE_);
            let pure = !most(WRITE) && us.iter().all(|u| u.acc != a || u.mode == COPYREF);
            if !own && !pure { refs.push(a); continue; }
            let Some(mut p) = top.filter(|p| p.ty != NONE) else { return if own { all(items, of, Some(whole), mode) } else { all(items, of, None, mode) } };
            let mut i = 0;
            while i < vals.len() {
                match (Self::holds(nodes, vals[i], p), Self::holds(nodes, p, vals[i])) {
                    (2, _) => { p = vals[i]; vals.remove(i); }
                    (_, 2) => { vals.remove(i); }
                    (0, 0) => i += 1,
                    _ => return all(items, of, Some(whole), mode),
                }
            }
            vals.push(p);
        }
        for &a in &refs {
            for u in us.iter().filter(|u| u.acc == a) { for p in &vals { if Self::holds(nodes, *p, u.at) == 1 { return all(items, of, Some(whole), mode); } } }
        }
        for p in &vals { items.push(Item { var: v, at: Some(*p), mode }); }
        for &(a, top) in &tops {
            let hit = vals.iter().position(|p| us.iter().filter(|u| u.acc == a).all(|u| Self::holds(nodes, *p, u.at) == 2));
            let _ = top;
            let some = vals.iter().any(|p| us.iter().any(|u| u.acc == a && Self::holds(nodes, *p, u.at) != 0));
            match hit {
                Some(i) => of[a as usize] = k0 + i as u32,
                None if some => return all(items, of, Some(whole), mode),
                None => { if items.last().unwrap().at.is_some() { items.push(Item { var: v, at: None, mode }); } of[a as usize] = items.len() as u32 - 1; }
            }
        }
    }
    /// Stores capture `k` of a closure being built at `ds`, and returns its type.
    fn capture(&mut self, clo: Ty, ds: Dst, k: u32, it: &Item, nodes: &[Node]) -> Ty {
        let x = self.vars[it.var as usize];
        let mut e = if self.slow { self.slow_var(it.var) } else { E { ty: x.ty, v: x.v } };
        let field = |s: &mut Self| { let q = s.addr(ds.p, ds.off); s.e1(op::FIELD, clo, q, k) };
        let Some(p) = it.at else {
            let ty = e.ty;
            let S(r) = self.addr_of(e) else { self.err("unsupported capture") };
            let m = if it.mode == WRITE { MUTREF } else { REF };
            if self.incl { self.note(r, it.mode, ty); }
            let f = field(self);
            self.store(t::USIZE, f, 0, r);
            return m << 24;
        };
        let scalar = matches!(e.v, Var(_));
        if !scalar && p.size != INF || p.node != 0 && nodes[p.node as usize].par != NONE {
            let mut path = vec![p.node];
            loop { let par = nodes[*path.last().unwrap() as usize].par; if par == NONE { break; } path.push(par); }
            let (mut r, mut o) = self.place(e);
            for n in path.iter().rev().skip(1) {
                let n = nodes[*n as usize];
                let Step::Field(i, ty) = n.step else { unreachable!() };
                let q = self.addr(r, o + n.off);
                (r, o) = (self.e1(op::FIELD, ty, q, i), 0);
            }
            e = E { ty: p.ty, v: L(r, o + p.off) };
        } else { e.ty = p.ty; }
        let e = self.rv(e);
        // Following a unique reference only to read is no write.
        if self.incl && it.mode != WRITE { if let S(r) | F(r, _) = e.v { if mods(self.sh(e.ty)) != 0 { self.note(r, READ, NONE); } } }
        let f = field(self);
        self.put(Dst { p: f, off: 0 }, e);
        e.ty
    }

    // ------------------------------------------------------------ end of the enclosing fn
    /// Checks that wait for final types, and closures whose result nothing determines because they do not return.
    #[cold]
    pub(super) fn check_later(&mut self) {
        for (ty, tk, req) in std::mem::take(&mut self.later) {
            let t = self.norm(ty, true);
            if self.is_var(t) { fail(tk, "type annotations needed"); }
            if t == t::NEVER { continue; }
            let en = mods(t) == 0 && t & LOCAL == 0 && self.adt_of(t).is_some() && self.cls(t) == Cls::Scalar;
            let thin = mods(t) != 0 && self.g.deref(t).0 > MUTREF && self.cls(t) == Cls::Scalar;
            let ptr = thin || matches!(self.lk_any(t), Lt::FnPtr(_));
            let ok = is_int(t) || t == t::BOOL || match req { 1 => false, 2 => t == t::CHAR || ptr, _ => t == t::CHAR || ptr || en };
            if !ok { fail(tk, format!("no such operation on type `{}`", self.tn(t))); }
        }
    }
    /// Publishes the closures of the fn, now that all types are known.
    #[inline(never)]
    pub(super) fn finish_closures(&mut self) {
        let g = self.g;
        let mut l = std::mem::take(&mut self.pclos);
        let known = |s: &Self, t: Ty, tk: u32| { let t = s.norm(t, true); if t & LOCAL != 0 { fail(tk, "type annotations needed"); } t };
        for c in &l {
            let (params, ret) = (known(self, c.params, c.tok), known(self, c.ret, c.tok));
            let caps: Vec<Ty> = c.caps.iter().map(|t| known(self, *t, c.tok)).collect();
            let caps0 = g.tylist.extend(&caps);
            let x = g.clos.at(c.id as usize);
            (x.caps, x.ncaps, x.kind, x.params, x.ret) = (caps0, caps.len() as u32, c.kind, params, ret);
        }
        for c in &mut l {
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.unsolved();
            self.settle_calls();
            self.b.settle(g);
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            g.clos.at(c.id as usize).kept = self.b.keep(g);
            std::mem::swap(&mut self.b, &mut c.body);
        }
        self.pool.extend(l.drain(..).map(|c| c.body));
        self.pclos = l;
    }
}
