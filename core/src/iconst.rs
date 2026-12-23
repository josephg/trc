//! `const { .. }` in a body: read with it, since their types are inferred together, but into a `Body` of its own, which the evaluator runs.
use super::*;

pub struct IConst { pub c: u32, pub ty: Ty, pub tok: u32, pub body: Body, /// Nothing gets there: it need not have a value.
    pub off: bool, /// See `Fx::cmut`.
    pub cmut: bool }

impl Fx<'_> {
    /// The cursor is at `const`.
    pub(super) fn inline_const(&mut self, want: Ty) -> E { self.p += 1; let want = if self.unsized_(want) { NONE } else { want }; let e = self.apart(want, false); if let L(..) = e.v() { self.const_use(e, 3) } else { e } }
    /// `&expr`, the cursor at `expr`, where that is constant: rustc makes it a static of its own, so that the reference lives on.
    #[inline(never)]
    pub(super) fn promoted(&mut self, want: Ty) -> E {
        self.bhd = 1;
        let e = if !self.whole && matches!(self.t() & 63, k::INT | k::CHAR | k::BYTE) && !matches!(self.peek(1), k::DOT | k::LB) { self.unary::<false>(want, ND) } else { self.apart(want, true) };
        if std::mem::replace(&mut self.bhd, 0) == 2 { self.unsure = false; let e = self.pre(e); let e = self.deref(e); self.bhd = 2; return e; }
        if std::mem::take(&mut self.unsure) && matches!(e.v(), L(..)) && !self.settled(e.ty()) { return self.temp(e); }
        if self.wide(e.ty()) && matches!(e.v(), M(..)) { let h = self.halves(e); if let Some(v) = self.wval(h) { let o = self.g.obj(Obj { unset: vec![], bytes: v.to_le_bytes().to_vec(), relocs: vec![], align: 16, cst: true, own: NONE, var: false }); return E::new(e.ty(), L(mk(OBJ, o), 0)); } }
        // Eight bytes do for any size it may turn out to have.
        if let S(r) = e.v() { if let Some(v) = self.b.cval(r) { let o = self.g.obj(Obj { unset: vec![], bytes: v.to_le_bytes().to_vec(), relocs: vec![], align: 8, cst: true, own: NONE, var: false }); return E::new(e.ty(), L(mk(OBJ, o), 0)); } }
        e
    }
    /// The same for `&&expr`, the cursor at the `&&`.
    pub(super) fn promoted2(&mut self, want: Ty) -> E { let want = if want != NONE && !self.is_var(want) && mods(self.sh(want)) != 0 { want } else { NONE }; let e = self.apart(want, true); if let L(..) = e.v() { self.pre(e) } else { e } }
    /// Is there a `ref`, and no `ref mut`, in the pattern `a..b`?
    pub(super) fn refs(&self, a: u32, b: u32) -> bool { let g = self.g; let mut r = false; for q in a..b { if g.tok(q) == kw(s::REF) { if g.tok(q + 1) == kw(s::MUT) { return false; } r = true; } } r }
    /// The primary at the cursor, the last bracket of which is at `q`, if it is constant and a method is called on it, or something taken by `[..]` out of it:
    /// what borrows it then may live on, as in `[1, 2].iter()`.
    #[inline]
    pub(super) fn borrowed(&mut self, q: u32) -> Option<E> {
        let g = self.g;
        // Most have a variable in them. What is behind them is far away.
        let t = g.tok(q + 1);
        if t & 63 == k::IDENT && self.scope.get((t >> 6) as usize).is_some_and(|v| *v != 0) && g.tok(q + 2) != k::PATH || t == kw(s::SELF) || self.cmode { return None; }
        let e = q + (g.tok(q) >> 6) + 1;
        // What is written to is no constant.
        if g.tok(e) & 63 == k::LB && g.tok(e + (g.tok(e) >> 6) + 1).wrapping_sub(k::EQ) <= k::OREQ - k::EQ { return None; }
        if matches!(g.tok(e) & 63, k::DOT | k::LB) && (g.tok(e) & 63 != k::DOT || matches!(g.tok(e + 2) & 63, k::LP | k::PATH | k::DOT)) && self.mutp != self.p { self.held_prim() } else { None }
    }
    #[cold]
    #[inline(never)]
    fn held_prim(&mut self) -> Option<E> {
        let p = self.p;
        self.unsure = false;
        let end = self.prom_primary(p, false);
        self.p = p;
        let end = end?;
        // A const does all this itself, and what has no fields is in no memory.
        self.hold(end)
    }
    /// The same for one that begins at `tk` with the path `d`, which has been read.
    #[inline(never)]
    fn held_path1(&mut self, tk: u32, d: &mut (Def, Def), call: bool) -> Option<E> {
        let q = std::mem::replace(&mut self.p, tk);
        let (n, m, own) = (self.targs.len(), self.tq.len(), self.pty);
        let r = if call { self.borrowed(q) } else if self.cmode || self.mutp == tk { None } else { self.held_prim() };
        if r.is_none() { if self.targs.len() != n || self.tq.len() != m { self.targs.clear(); self.tq.clear(); if let P::Def(a, b) = self.path() { *d = (a, b); } } else { self.pty = own; } self.p = q; }
        r
    }
    #[inline]
    pub(super) fn held_path(&mut self, tk: u32, d: &mut (Def, Def)) -> Option<E> {
        match self.t() & 63 {
            k::DOT if dk(d.1) == d::CONST => self.held_path1(tk, d, false),
            k::LP if matches!(dk(d.1), d::CTOR | d::VARIANT) => self.held_path1(tk, d, true),
            k::LC if !self.nostruct => self.held_path1(tk, d, true),
            _ => None,
        }
    }
    /// A scrutinee that is constant and ends at the token `t`, if the patterns have a `ref`.
    pub(super) fn held_all(&mut self, t: u32) -> Option<E> {
        if self.cmode || !matches!(self.t() & 63, k::INT..=k::BSTR | k::LP | k::LB | k::IDENT | k::LT | k::NTO | k::MACID | k::LC | k::MINUS | k::BANG | k::KW) || self.t() & 63 == k::IDENT && self.scope.get((self.t() >> 6) as usize).is_some_and(|v| *v != 0) && self.peek(1) != k::PATH { return None; }
        let p = self.p;
        let ends = |s: &Self, q: &u32| s.g.tok(*q) & 63 == t || t == k::SEMI && s.g.tok(*q) == kw(s::ELSE);
        self.unsure = false;
        let one = self.prom_unary(p, false);
        let end = match one { Some(q) if !ends(self, &q) => self.prom_expr(p, false), _ => one };
        self.p = p;
        let q = end.filter(|q| ends(self, q))?;
        if t == k::LC && self.g.tok(p - 1) == kw(s::MATCH) {
            if !self.refs(q + 1, q + (self.g.tok(q) >> 6)) { return None; }
        }
        self.whole = end != one;
        self.hold(NONE)
    }
    /// `&K[0]` and `&K.x`, where the constant `K` is a pointer, are in what that points to, say a static, and no copy.
    pub(super) fn behind(&mut self, e: E) -> E {
        if std::mem::replace(&mut self.bhd, 0) != 1 { return e; }
        let L(p, o) = e.v() else { return e };
        let mut q = p;
        while rk(q) == TMP && matches!(self.b.insts[ri(q)].op, op::ELEM | op::FIELD | op::PADD) { q = self.b.insts[ri(q)].a; }
        if rk(q) != TMP || self.b.insts[ri(q)].op != op::LOAD { return e; }
        self.bhd = 2;
        E::new(self.ptr_to(self.sh(e.ty()), REF), S(self.addr(p, o)))
    }
    fn hold(&mut self, end: u32) -> Option<E> {
        let old = std::mem::replace(&mut self.stop, end);
        let e = self.promoted(NONE);
        self.stop = old;
        self.bhd = 0;
        Some(e)
    }
    fn settled(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if t & LOCAL == 0 { return !self.nd(t) && !self.g.cells(t); }
        if mods(t) != 0 { return true; }
        match self.lk(t) { Lt::IntVar | Lt::FloatVar => true, Lt::Array(e, _) => self.settled(e), Lt::Tuple(a, n) => !self.nd(t) && (a..a + n).all(|i| self.settled(self.telem(t, i, 0))),
            // Its own cells are those it has with any arguments.
            Lt::App(d, a, n) => !self.nd(t) && (a..a + n).all(|i| self.settled(self.telem(t, i, 0))) && { let l: Vec<Ty> = (a..a + n).map(|i| { let x = self.sh(self.telem(t, i, 0)); if x & LOCAL != 0 { t::I32 } else { x } }).collect(); !self.g.cells(self.g.intern_app(d, &l)) },
            _ => false }
    }
    /// A constant number that is borrowed gets an address.
    #[inline]
    pub(super) fn fixed(&mut self, e: E) -> E { if let S(r) = e.v() { if matches!(rk(r), IMM | BIG) && !self.cmode && mods(self.sh(e.ty())) == 0 { return self.pinned(e, r); } } e }
    #[cold]
    #[inline(never)]
    fn pinned(&mut self, e: E, r: Ref) -> E { let v = self.b.cval(r).unwrap(); let o = self.g.obj(Obj { unset: vec![], bytes: v.to_le_bytes().to_vec(), relocs: vec![], align: 8, cst: true, own: NONE, var: false }); E::new(e.ty(), L(mk(OBJ, o), 0)) }
    /// May the operand of `&` at the cursor be promoted?
    #[inline]
    pub(super) fn promotable(&mut self) -> bool {
        match self.t() & 63 {
            k::IDENT | k::KW if self.scope.get((self.t() >> 6) as usize).is_some_and(|v| *v != 0) && self.peek(1) != k::PATH => false,
            k::INT..=k::BSTR | k::MACID | k::LP | k::LB | k::LC | k::MINUS | k::BANG | k::AND | k::ANDAND | k::IDENT | k::KW | k::LT | k::NTO => { let p = self.p; self.unsure = false; let r = self.prom_unary(p, false).is_some(); self.p = p; r && !(self.unsure && self.g.tok(p - 1) == k::ANDAND) }
            _ => false,
        }
    }
    /// The end of the operand at `q`, if it is constant. `num`: it must be a number, since for other types an operator is a call.
    fn prom_unary(&mut self, q: u32, num: bool) -> Option<u32> {
        let g = self.g;
        let p = q;
        let mut q = match g.tok(q) & 63 {
            k::MINUS | k::BANG => return self.prom_unary(q + 1, true),
            k::AND | k::ANDAND if !num && g.tok(q + 1) != kw(s::MUT) => { let e = self.prom_unary(q + 1, false); return e.filter(|_| !self.unsure); }
            _ => self.prom_primary(q, num)?,
        };
        let mut first = true;
        loop {
            q = match g.tok(q) & 63 {
                k::DOT if matches!(g.tok(q + 1) & 63, k::INT | k::FLOAT) || g.tok(q + 1) & 63 == k::IDENT && !matches!(g.tok(q + 2) & 63, k::LP | k::PATH) => q + 2,
                k::LB if g.tok(q + 1) & 63 == k::INT && g.tok(q + 2) == k::RB => { if first && self.prom_len(p, q).is_some_and(|n| g.tok(q + 1) >> 6 >= n) { return None; } q + 3 }
                // An index that is a constant, if it is known to be within.
                k::LB if g.tok(q + 1) & 63 == k::IDENT && first => {
                    let end = q + (g.tok(q) >> 6);
                    let n = self.prom_len(p, q)?;
                    self.prom_unary(q + 1, true).filter(|e| *e == end)?;
                    self.p = q + 1;
                    let P::Def(_, v) = self.path() else { return None };
                    self.targs.clear(); self.tq.clear();
                    if dk(v) != d::CONST || { let c = &g.consts[di(v)]; c.np != 0 || { crate::ceval::need(g, di(v)); c.val as u64 >= n as u64 } } { return None; }
                    end + 1
                }
                k::DOT | k::LB | k::LP | k::MACID | k::ODD => return None,
                _ => return Some(q),
            };
            first = false;
        }
    }
    /// How many elements the constant operand `p..q` has, if it is an array that shows it.
    fn prom_len(&mut self, p: u32, q: u32) -> Option<u32> {
        let g = self.g;
        let (t, end) = (g.tok(p), q - 1);
        if t & 63 == k::LB && p + (t >> 6) == end {
            let (mut n, mut i, mut last) = (0, p + 1, k::COMMA);
            while i < end {
                last = g.tok(i);
                if last == k::SEMI { return (g.tok(i + 1) & 63 == k::INT && i + 2 == end).then(|| g.tok(i + 1) >> 6); }
                n += (last == k::COMMA) as u32;
                i += if matches!(last & 63, k::LP | k::LB | k::LC | k::NTO) { (last >> 6) + 1 } else { 1 };
            }
            return Some(n + (last != k::COMMA) as u32);
        }
        if t & 63 != k::IDENT && t & 63 != k::LT && t != kw(s::SELFTY) { return None; }
        self.p = p;
        let P::Def(_, v) = self.path() else { return None };
        self.targs.clear(); self.tq.clear();
        if self.p != q || dk(v) != d::CONST { return None; }
        match g.consts[di(v)].ty { c if c >= t::NPRIM && mods(c) == 0 => match g.tys[c as usize] { Tk::Array(_, n) => Some(n), _ => None }, _ => None }
    }
    fn prom_expr(&mut self, q: u32, num: bool) -> Option<u32> {
        let g = self.g;
        let range = |q: u32| !num && matches!(g.tok(q), k::DOT2 | k::DOT2EQ);
        let q = if range(q) { q } else { self.prom_ops(q, num)? };
        if !range(q) { return Some(q); }
        if matches!(g.tok(q + 1) & 63, k::RP | k::RB | k::RC | k::NTC | k::COMMA | k::SEMI | k::EOF) || self.nostruct && g.tok(q + 1) & 63 == k::LC { return Some(q + 1); }
        self.prom_ops(q + 1, false)
    }
    fn prom_ops(&mut self, q: u32, num: bool) -> Option<u32> {
        let g = self.g;
        let binary = |t: u32| matches!(t & 63, k::PLUS | k::MINUS | k::STAR | k::SLASH | k::PCT | k::AND | k::OR | k::XOR | k::SHL | k::SHR | k::EQEQ | k::NE | k::LT | k::GT | k::LE | k::GE | k::ANDAND | k::OROR);
        let mut lhs = q;
        let mut e = self.prom_cast(q, num)?;
        // Now it is known to be an operand.
        if !num && binary(g.tok(e)) { self.prom_cast(q, true)?; }
        while binary(g.tok(e)) {
            if matches!(g.tok(e), k::SLASH | k::PCT) && !self.prom_div(e + 1, g.tok(lhs) & 63 == k::INT && lhs + 1 == e) { return None; }
            lhs = e + 1;
            e = self.prom_cast(lhs, true)?;
        }
        Some(e)
    }
    /// An operand and the casts behind it.
    fn prom_cast(&mut self, q: u32, num: bool) -> Option<u32> {
        let mut e = self.prom_unary(q, false)?;
        if self.g.tok(e) != kw(s::AS) { return if num { self.prom_unary(q, true) } else { Some(e) }; }
        let mut n = self.prom_unary(q, true).is_some();
        while self.g.tok(e) == kw(s::AS) {
            self.p = e + 1;
            let to = self.ty();
            // The address of something is not known.
            if to < t::NPRIM && !n && !self.prom_enum(q, e) { return None; }
            (n, e) = (to < t::NPRIM, self.p);
        }
        (n || !num).then_some(e)
    }
    /// Is `q..e` a path to a variant, or to a constant that is no pointer? Its cast is one to a number.
    fn prom_enum(&mut self, q: u32, e: u32) -> bool {
        let t = self.g.tok(q);
        if t & 63 != k::IDENT && t & 63 != k::LT && t != kw(s::SELFTY) && t != kw(s::CRATE) { return false; }
        self.p = q;
        let P::Def(_, v) = self.path() else { return false };
        self.targs.clear(); self.tq.clear();
        self.p == e && (dk(v) == d::VARIANT || dk(v) == d::CONST && { let c = self.g.consts[di(v)].ty; c > t::NPRIM && mods(c) == 0 && matches!(self.g.tys[c as usize], Tk::Enum(_)) })
    }
    /// Is what follows a `/` a number that is known not to fail? `lit`: a literal is divided, which is not the least number.
    fn prom_div(&mut self, q: u32, lit: bool) -> bool {
        let g = self.g;
        let t = g.tok(q);
        if matches!(t & 63, k::INT | k::FLOAT) { return t & 63 == k::FLOAT || t >> 6 != 0; }
        if t == k::MINUS { let t = g.tok(q + 1); return t & 63 == k::FLOAT || t & 63 == k::INT && t >> 6 != 0 && (t >> 6 != 1 || lit); }
        if t & 63 != k::IDENT && t & 63 != k::LT && t != kw(s::SELFTY) { return false; }
        self.p = q;
        let r = match self.path() {
            P::Def(_, v) if dk(v) == d::CONST => { let c = &g.consts[di(v)]; c.kind == 0 && c.np == 0 && c.ty < t::NPRIM && (is_float(c.ty) || { crate::ceval::need(g, di(v)); c.val != 0 && (lit || c.val as i64 != -1) }) }
            _ => false,
        };
        self.targs.clear(); self.tq.clear();
        r
    }
    /// Expressions up to the closing bracket at `end`.
    fn prom_list(&mut self, mut q: u32, end: u32, num: bool) -> Option<u32> {
        let ns = std::mem::replace(&mut self.nostruct, false);
        while q < end { let e = self.prom_expr(q, num).filter(|e| *e == end || self.g.tok(*e) == k::COMMA); q = match e { Some(e) => e + (e != end) as u32, _ => { self.nostruct = ns; return None; } }; }
        self.nostruct = ns;
        Some(end + 1)
    }
    /// A block of constants, of which the last is its value.
    fn prom_block(&mut self, q: u32, num: bool) -> Option<u32> {
        let end = q + (self.g.tok(q) >> 6);
        let ns = std::mem::replace(&mut self.nostruct, false);
        let mut e = self.prom_expr(q + 1, num);
        while let Some(q) = e.filter(|q| self.g.tok(*q) == k::SEMI) { e = self.prom_expr(q + 1, num); }
        self.nostruct = ns;
        e.filter(|e| *e == end).map(|e| e + 1)
    }
    fn prom_primary(&mut self, q: u32, num: bool) -> Option<u32> {
        let g = self.g;
        let t = g.tok(q);
        let end = q + (t >> 6);
        match t & 63 {
            k::INT..=k::BYTE => Some(q + 1),
            k::LC => self.prom_block(q, num),
            k::KW if t >> 6 == s::UNSAFE && g.tok(q + 1) & 63 == k::LC => self.prom_block(q + 1, num),
            // Whatever is in it. What type it has is not known yet, but what the borrow depends on is seen later.
            k::KW if t >> 6 == s::CONST && g.tok(q + 1) & 63 == k::LC => {
                let e = self.prom_block(q + 1, num);
                if e.is_none() && !num { self.unsure = true; return Some(q + 2 + (g.tok(q + 1) >> 6)); }
                e
            }
            // These choose nothing.
            k::KW if t >> 6 == s::LOOP && g.tok(q + 1) & 63 == k::LC && g.tok(q + 2) == kw(s::BREAK) => { let end = q + 1 + (g.tok(q + 1) >> 6); self.prom_expr(q + 3, num).filter(|e| *e + (g.tok(*e) == k::SEMI) as u32 == end).map(|_| end + 1) }
            k::KW if t >> 6 == s::MATCH => {
                let ns = std::mem::replace(&mut self.nostruct, true);
                let e = self.prom_expr(q + 1, false);
                self.nostruct = ns;
                let q = e.filter(|e| g.tok(*e) & 63 == k::LC && g.tok(*e + 1) == kw(s::UNDERSCORE) && g.tok(*e + 2) == k::FATARROW)?;
                let end = q + (g.tok(q) >> 6);
                self.prom_expr(q + 3, num).filter(|e| *e + (g.tok(*e) == k::COMMA) as u32 == end).map(|_| end + 1)
            }
            // An item in a block.
            k::MACID if t >> 6 == s::MACRO_RULES => None,
            k::MACID => {
                let p = std::mem::replace(&mut self.p, q);
                let (s, e, after) = self.expand();
                self.p = p;
                self.early.push((q, (s, e, after)));
                self.x.depth += 1;
                let ns = std::mem::replace(&mut self.nostruct, false);
                let r = if s == e { None } else { self.prom_expr(s, num) };
                self.nostruct = ns;
                self.x.depth -= 1;
                r.filter(|r| *r == e).map(|_| after)
            }
            k::STR | k::BSTR if !num => Some(q + 1),
            k::LP | k::NTO => { if num && t & 63 == k::LP && self.has_comma(q + 1, end) { return None; } self.prom_list(q + 1, end, num) }
            k::LB if !num => {
                if q + 1 == end { return Some(end + 1); }
                let e = self.prom_expr(q + 1, false)?;
                if g.tok(e) == k::SEMI { return Some(end + 1); }
                self.prom_list(q + 1, end, false)
            }
            k::KW if matches!(t >> 6, s::TRUE | s::FALSE) => Some(q + 1),
            k::IDENT | k::LT | k::KW | k::SHL if t & 63 != k::KW || matches!(t >> 6, s::SELFTY | s::CRATE | s::SUPER | s::SELF) => {
                if t & 63 != k::LT && t & 63 != k::SHL && self.var_at(q, t >> 6) != 0 && g.tok(q + 1) != k::PATH { return None; }
                self.p = q;
                let (td, vd) = match self.path() { P::Def(a, b) => (a, b), P::MinMax(..) | P::Par(..) => return Some(self.p), P::SizeOf(_) if g.tok(self.p) & 63 == k::LP && g.tok(self.p + 1) == k::RP => return Some(self.p + 2), _ => return None };
                self.targs.clear(); self.tq.clear();
                let (q, u) = (self.p, g.tok(self.p));
                let td = if u & 63 == k::LC && !self.nostruct { self.unalias(td) } else { 0 };
                let adt = match dk(vd) {
                    d::CONST => { let c = &g.consts[di(vd)]; return (c.kind == 0 && (if num { c.ty < t::NPRIM } else { c.ty != 0 && (!self.nd(c.ty) && !g.cells(c.ty) || c.np == 0 && { crate::ceval::need(g, di(vd)); !c.scalar && c.holds == 0 }) })).then_some(q); }
                    // Those that rustc marks as `rustc_promotable`.
                    d::FN if u & 63 == k::LP && g.tok(q + 1) == k::RP && g.in_core(g.fns[di(vd)].module) => return matches!(g.name(g.fns[di(vd)].name), "size_of" | "align_of" | "min_value" | "max_value").then_some(q + 2).or_else(|| (!num && matches!(g.name(g.fns[di(vd)].name), "null" | "null_mut")).then_some(q + 2)),
                    _ if num => return None,
                    d::VARIANT => g.variants[di(vd)].adt,
                    d::CTOR => di(vd) as u32,
                    d::FN if u & 63 != k::LP => return Some(q),
                    _ if td != 0 && dk(td) == d::TYPE => match g.tys[di(td)] { Tk::Struct(a) | Tk::App(a, ..) => a, _ => return None },
                    _ => return None,
                };
                if g.adts[adt as usize].drop != 0 { return None; }
                let end = q + (u >> 6);
                match u & 63 {
                    k::LP => self.prom_list(q + 1, end, false),
                    k::LC if td != 0 || dk(vd) == d::VARIANT && !self.nostruct => {
                        let mut q = q + 1;
                        while q < end { if g.tok(q) == k::DOT2 { return self.prom_expr(q + 1, false).filter(|e| *e == end).map(|e| e + 1); } if g.tok(q + 1) != k::COLON { return None; } q = self.prom_expr(q + 2, false)?; if q < end { if g.tok(q) != k::COMMA { return None; } q += 1; } }
                        Some(end + 1)
                    }
                    _ => Some(q),
                }
            }
            _ => None,
        }
    }
    /// The block, or if `one` the operand, at the cursor, read as a constant.
    #[cold]
    #[inline(never)]
    fn apart(&mut self, want: Ty, one: bool) -> E {
        use std::mem::{replace, take};
        let g = self.g;
        let tk = self.p;
        let want = if want == NONE && !one { self.newvar(false) } else { want };
        // In a branch that is not taken it must have one.
        let off = self.dead && (self.cold == NONE || self.b.insts[(self.cold as usize).min(self.b.insts.len())..].iter().any(|i| matches!(i.op, op::JMP | op::RET | op::RETG | op::TRAP)));
        let mut inner = self.pool.pop().unwrap_or_default();
        inner.clear();
        let outer = replace(&mut self.b, inner);
        let flow = (self.block_start, self.last_call, self.last_side, self.dead, self.div, self.nostruct, (self.cmode, self.kctx), self.holes, std::mem::replace(&mut self.cold, NONE), std::mem::take(&mut self.cmut));
        let saved = (self.ret, self.rdst, self.gret, take(&mut self.loopstack), take(&mut self.cx), self.tagc, self.bind_base);
        let up = (self.incl, self.fast, self.vbase, self.dr, take(&mut self.d), self.unal.len());
        (self.block_start, self.last_call, self.last_side, self.dead, self.div, self.nostruct, (self.cmode, self.kctx)) = (0, 0, 0, false, false, one && flow.5, (true, true));
        (self.ret, self.rdst, self.gret, self.tagc, self.incl, self.fast, self.dr) = (NONE, ND, NOREF, NOTAG, false, 0, *g.dr);
        self.whalf.0 = NOREF;
        if self.dr { self.reset_drops(); }
        // Variables are not to be seen in here, macros are.
        let mac = *g.nsym;
        let mark = self.undo.len();
        let mut hid: Vec<(u32, u32)> = vec![];
        for i in 0..mark { let n = self.undo[i].0; if n as usize != mac && !hid.iter().any(|h| h.0 == n) { hid.push((n, replace(&mut self.scope[n as usize], 0))); } }
        let (ty, known) = self.const_expr(want, one, !one);
        let ty = if one { ty } else { want };
        for (n, v) in hid { self.scope[n as usize] = v; }
        let plain = known.filter(|_| !self.gener && self.b.insts.iter().all(|i| i.op == op::NOP));
        if plain.is_none() { self.store_init(ty); if self.dr { self.elab(); } }
        let body = replace(&mut self.b, outer);
        self.whalf.0 = NOREF;
        (self.ret, self.rdst, self.gret, self.loopstack, self.cx, self.tagc, self.bind_base) = saved;
        let cmut = self.cmut;
        (self.block_start, self.last_call, self.last_side, self.dead, self.div, self.nostruct, (self.cmode, self.kctx), self.holes, self.cold, self.cmut) = flow;
        self.unal.truncate(up.5);
        (self.incl, self.fast, self.vbase, self.dr, self.d) = (up.0, up.1, up.2, up.3, up.4);
        if let Some(v) = plain { self.pool.push(body); return E::new(ty, S(self.imm(v))); }
        let np = self.psc.len() as u32;
        let c = g.consts.extend(&[Konst { name: s::UNDERSCORE, module: self.module, self_ty: NONE, tok: tk, ty: NONE, state: 1, kind: 0, unsaf: false, val: 0, obj: 0, scalar: false, holds: 0, import: 0, igt: 0, tr: 0, np, b0: 0, nb: 0, vis: 0 }]);
        self.iconsts.push(IConst { c, ty, tok: tk, body, off, cmut });
        let l: Vec<Ty> = (0..np).map(|i| t::PARAM0 + i).collect();
        let a = self.intern_tuple(&l);
        let r = self.raw(op::ACADDR, 0, t::USIZE, c, a);
        self.roots.push((r, ty));
        E::new(ty, L(r, 0))
    }
    /// Types are known now. Those outside of generic fns get their values, the others are kept for the instances.
    #[cold]
    #[inline(never)]
    pub(super) fn finish_consts(&mut self) {
        let g = self.g;
        for mut c in std::mem::take(&mut self.iconsts) {
            let ty = self.norm(c.ty, true);
            if ty & LOCAL != 0 { fail(c.tok, "type annotations needed"); }
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.unsolved();
            self.settle_calls();
            let k = g.consts.at(c.c as usize);
            k.ty = ty;
            if k.np != 0 { self.b.settle(g); }
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            if k.np != 0 { g.kbodies.set(c.c as usize, self.b.keep(g)); }
            std::mem::swap(&mut self.b, &mut c.body);
            if k.np == 0 && !c.off { c.body.ltres.clone_from(&self.b.ltres); crate::ceval::settle_value(g, c.c as usize, &c.body, c.cmut); }
            k.state = 2;
            self.pool.push(c.body);
        }
        crate::ceval::later(g);
    }
}
