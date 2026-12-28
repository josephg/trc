//! `const { .. }` in a body: read with it, since their types are inferred together, but into a `Body` of its own, which
//! the evaluator runs.
use super::*;

pub struct IConst {
    pub c: ConstId,
    pub ty: Ty,
    pub tok: u32,
    pub body: Body,
    /// Nothing gets there: it need not have a value.
    pub off: bool,
    /// See `Fx::cmut`.
    pub cmut: bool,
}

/// How far the body is in which a constant stands, while that is read into one of its own: the fields of the same
/// names.
struct Outer {
    b: Body,
    block_start: u32,
    last_call: u32,
    last_side: u32,
    dead: bool,
    div: bool,
    nostruct: bool,
    cmode: bool,
    kctx: bool,
    holes: bool,
    cold: u32,
    cmut: bool,
    ret: Ty,
    rdst: Dst,
    gret: Ref,
    loopstack: Vec<u32>,
    cx: Vec<LoopCx>,
    tagc: (Ref, u32, Ref, bool, Ty),
    bind_base: usize,
    incl: bool,
    fast: u32,
    vbase: u32,
    dr: bool,
    d: drops::Drops,
    about: About,
}

impl Fx<'_> {
    /// The cursor is at `const`.
    pub(super) fn inline_const(&mut self, want: Ty) -> E {
        self.p += 1;
        let want = if self.unsized_(want) { Ty::NONE } else { want };
        let e = self.apart(want, false);
        if let L(..) = e.v() {
            self.const_use(e, Holds::ANYTHING)
        } else {
            e
        }
    }
    /// `&expr`, the cursor at `expr`, where that is constant: rustc makes it a static of its own, so that the reference
    /// lives on.
    #[inline(never)]
    pub(super) fn promoted(&mut self, want: Ty) -> E {
        self.bhd = Behind::Asked;
        let e = if !self.whole
            && matches!(self.t().kind(), k::INT | k::CHAR | k::BYTE)
            && !matches!(self.peek(1), k::DOT | k::LB)
        {
            self.unary::<false>(want, ND)
        } else {
            self.apart(want, true)
        };
        if std::mem::replace(&mut self.bhd, Behind::No) == Behind::Found {
            self.unsure = false;
            let e = self.pre(e);
            let e = self.deref(e);
            self.bhd = Behind::Found;
            return e;
        }
        if std::mem::take(&mut self.unsure) && matches!(e.v(), L(..)) && !self.settled(e.ty()) {
            return self.temp(e);
        }
        if self.wide(e.ty()) && matches!(e.v(), M(..)) {
            let h = self.halves(e);
            if let Some(v) = self.wval(h) {
                let o = self.g.obj(Obj::constant(v.to_le_bytes().to_vec(), 16));
                return E::new(e.ty(), L(mk(OBJ, o), 0));
            }
        }
        // Eight bytes do for any size it may turn out to have.
        if let S(r) = e.v() {
            if let Some(v) = self.b.cval(r) {
                let o = self.g.obj(Obj::constant(v.to_le_bytes().to_vec(), 8));
                return E::new(e.ty(), L(mk(OBJ, o), 0));
            }
        }
        e
    }
    /// The same for `&&expr`, the cursor at the `&&`.
    pub(super) fn promoted2(&mut self, want: Ty) -> E {
        let want = if want != Ty::NONE && !self.is_var(want) && mods(self.sh(want)) != 0 {
            want
        } else {
            Ty::NONE
        };
        let e = self.apart(want, true);
        if let L(..) = e.v() {
            self.pre(e)
        } else {
            e
        }
    }
    /// Is there a `ref`, and no `ref mut`, in the pattern `a..b`?
    pub(super) fn refs(&self, a: u32, b: u32) -> bool {
        let g = self.g;
        let mut r = false;
        for q in a..b {
            if g.tok(q) == kw(s::REF) {
                if g.tok(q + 1) == kw(s::MUT) {
                    return false;
                }
                r = true;
            }
        }
        r
    }
    /// The primary at the cursor, the last bracket of which is at `q`, if it is constant and a method is called on it,
    /// or something taken by `[..]` out of it: what borrows it then may live on, as in `[1, 2].iter()`.
    #[inline]
    pub(super) fn borrowed(&mut self, q: u32) -> Option<E> {
        let g = self.g;
        // Most have a variable in them. What is behind them is far away.
        let t = g.tok(q + 1);
        if t.kind() == k::IDENT
            && self.scope.get(t.payload() as usize).is_some_and(|v| *v != 0)
            && g.tok(q + 2) != k::PATH
            || t == kw(s::SELF) && g.tok(q + 2) != k::PATH
            || self.cmode
        {
            return None;
        }
        let e = q + g.tok(q).payload() + 1;
        // What is written to is no constant.
        if g.tok(e).kind() == k::LB && g.tok(e + g.tok(e).payload() + 1).wrapping_sub(k::EQ) <= k::OREQ - k::EQ {
            return None;
        }
        // `&*Align([1, 2])`: `deref` borrows the operand, and nobody can write to it as nothing follows.
        if self.lent_star == self.p && !matches!(g.tok(e).kind(), k::DOT | k::LB | k::LP) {
            let held = self.held_prim();
            if held.is_some() {
                self.lent_star = NONE;
            }
            return held;
        }
        if matches!(g.tok(e).kind(), k::DOT | k::LB)
            && (g.tok(e).kind() != k::DOT || matches!(g.tok(e + 2).kind(), k::LP | k::PATH | k::DOT))
            && self.mutp != self.p
        {
            self.held_prim()
        } else {
            None
        }
    }
    #[cold]
    #[inline(never)]
    fn held_prim(&mut self) -> Option<E> {
        let end = self.end_of_primary()?;
        // A const does all this itself, and what has no fields is in no memory.
        Some(self.hold(end))
    }
    /// The same for one that begins at `tk` with the path `d`, which has been read.
    #[inline(never)]
    fn held_path1(&mut self, tk: u32, d: &mut (Def, Def), call: bool) -> Option<E> {
        let q = std::mem::replace(&mut self.p, tk);
        let (n, m, own) = (self.targs.len(), self.tq.len(), self.pty);
        // What the path asked of types is asked again if it is read again.
        let mut asked = vec![];
        if !self.pending.is_empty() {
            self.pending.retain(|o| {
                let own = o.tk.token().is_some_and(|at| (tk..q).contains(&at));
                if own {
                    asked.push(*o);
                }
                !own
            });
        }
        let r = if call {
            self.borrowed(q)
        } else if self.cmode || self.mutp == tk {
            None
        } else {
            self.held_prim()
        };
        if r.is_none() {
            if self.targs.len() != n || self.tq.len() != m {
                self.targs.clear();
                self.tq.clear();
                if let P::Def(a, b) = self.path() {
                    *d = (a, b);
                }
            } else {
                self.pty = own;
                self.pending.append(&mut asked);
            }
            self.p = q;
        }
        r
    }
    #[inline]
    pub(super) fn held_path(&mut self, tk: u32, d: &mut (Def, Def)) -> Option<E> {
        match self.t().kind() {
            k::DOT if dk(d.1) == d::CONST => self.held_path1(tk, d, false),
            k::LP if matches!(dk(d.1), d::CTOR | d::VARIANT) => self.held_path1(tk, d, true),
            k::LC if !self.nostruct => self.held_path1(tk, d, true),
            _ => None,
        }
    }
    /// A scrutinee that is constant and ends at the token `t`, if the patterns have a `ref`.
    pub(super) fn held_all(&mut self, t: u32) -> Option<E> {
        if self.cmode
            || !matches!(
                self.t().kind(),
                k::INT
                    ..=k::BSTR
                        | k::LP
                        | k::LB
                        | k::IDENT
                        | k::LT
                        | k::NTO
                        | k::MACID
                        | k::LC
                        | k::MINUS
                        | k::BANG
                        | k::KW
                        | k::PATH
                        | k::SHL
            )
            || self.t().kind() == k::IDENT
                && self.scope.get(self.t().payload() as usize).is_some_and(|v| *v != 0)
                && self.peek(1) != k::PATH
        {
            return None;
        }
        let is_end = |s: &Self, q: u32| s.g.tok(q).kind() == t || t == k::SEMI && s.g.tok(q) == kw(s::ELSE);
        let (q, is_whole) = self.end_of_expression(is_end)?;
        if t == k::LC && self.g.tok(self.p - 1) == kw(s::MATCH) {
            if !self.refs(q + 1, q + self.g.tok(q).payload()) {
                return None;
            }
        }
        self.whole = is_whole;
        Some(self.hold(NONE))
    }
    /// `&K[0]` and `&K.x`, where the constant `K` is a pointer, are in what that points to, say a static, and no copy.
    pub(super) fn behind(&mut self, e: E) -> E {
        if std::mem::replace(&mut self.bhd, Behind::No) != Behind::Asked {
            return e;
        }
        // One without a size can only be borrowed.
        if self.unsized_(e.ty()) {
            self.bhd = Behind::Found;
            let v = self.addr_of(e);
            return E::new(self.ptr_to(self.sh(e.ty()), REF), v);
        }
        let L(p, o) = e.v() else { return e };
        let mut q = p;
        while rk(q) == TMP && matches!(self.b.insts[ri(q)].op(), op::ELEM | op::FIELD | op::PADD) {
            q = self.b.insts[ri(q)].a;
        }
        // `&b"ab"[0]`: in the text.
        if rk(q) != OBJ && (rk(q) != TMP || self.b.insts[ri(q)].op() != op::LOAD) {
            return e;
        }
        self.bhd = Behind::Found;
        E::new(self.ptr_to(self.sh(e.ty()), REF), S(self.addr(p, o)))
    }
    /// Reads the constant at the cursor, up to the token `end` or as far as it goes.
    fn hold(&mut self, end: u32) -> E {
        let old = std::mem::replace(&mut self.stop, end);
        let e = self.promoted(Ty::NONE);
        self.stop = old;
        self.bhd = Behind::No;
        e
    }
    fn settled(&self, t: Ty) -> bool {
        let t = self.sh(t);
        if !t.is_local() {
            return !self.nd(t) && !self.g.cells(t);
        }
        if mods(t) != 0 {
            return true;
        }
        match self.lk(t) {
            Lt::IntVar | Lt::FloatVar => true,
            Lt::Array(e, _) => self.settled(e),
            Lt::Tuple(a) => !self.nd(t) && self.telems(a).all(|x| self.settled(x)),
            // Its own cells are those it has with any arguments.
            Lt::App(d, a) => {
                !self.nd(t) && self.telems(a).all(|x| self.settled(x)) && {
                    let l: Vec<Ty> = self
                        .telems(a)
                        .map(|x| {
                            let x = self.sh(x);
                            if x.is_local() {
                                t::I32
                            } else {
                                x
                            }
                        })
                        .collect();
                    !self.g.cells(self.g.intern_app(d, &l))
                }
            }
            _ => false,
        }
    }
    /// A constant number that is borrowed gets an address.
    #[inline]
    pub(super) fn fixed(&mut self, e: E) -> E {
        if let S(r) = e.v() {
            if matches!(rk(r), IMM | BIG) && !self.cmode && mods(self.sh(e.ty())) == 0 {
                return self.pinned(e, r);
            }
        }
        e
    }
    #[cold]
    #[inline(never)]
    fn pinned(&mut self, e: E, r: Ref) -> E {
        let v = self.b.cval(r).unwrap();
        let o = self.g.obj(Obj::constant(v.to_le_bytes().to_vec(), 8));
        E::new(e.ty(), L(mk(OBJ, o), 0))
    }
    /// The block, or if `one` the operand, at the cursor, read as a constant.
    #[cold]
    #[inline(never)]
    pub(super) fn apart(&mut self, want: Ty, one: bool) -> E {
        use std::mem::{replace, take};
        let tok = self.p;
        let want = if want == Ty::NONE && !one {
            self.newvar(false)
        } else {
            want
        };
        // In a branch that is not taken it must have one.
        let behind = |cold: u32| &self.b.insts[(cold as usize).min(self.b.insts.len())..];
        let off = self.dead && (self.cold == NONE || behind(self.cold).iter().any(|i| i.op().ends()));
        let outer = self.leave_body(one);
        let hidden = self.hide_variables();
        let (prom, over) = (replace(&mut self.prom, one), take(&mut self.over));
        let odds = self.odds.len();
        let (found, known) = self.const_expr(want, one, !one);
        if self.odds.len() > odds {
            self.settle_odds(odds);
        }
        let overflows = replace(&mut self.over, over);
        self.prom = prom;
        let ty = if one { found } else { want };
        for (name, variable) in hidden {
            self.scope[name as usize] = variable;
        }
        let plain = known.filter(|_| !self.gener && self.b.insts.iter().all(|i| i.op() == op::NOP));
        if plain.is_none() {
            self.store_init(ty);
            if self.bdr {
                self.elab();
            }
        }
        let cmut = self.cmut;
        let body = self.back_to(outer);
        if overflows && !self.dead {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            self.tell(pn::EXPLICIT);
            self.dead = true;
        }
        // A part of a constant keeps its place in it, and with that the alignment of the whole.
        if let Some((p, o)) = self.within.take() {
            if body.insts.iter().all(|i| !matches!(i.op(), op::CALL | op::TRAP)) && !overflows {
                self.pool.push(body);
                return E::new(ty, L(p, o));
            }
        }
        if let Some(v) = plain {
            self.pool.push(body);
            return E::new(ty, S(self.imm(v)));
        }
        self.const_of_body(IConst { c: self.new_unnamed(tok, one, self.psc.len() as u32), ty, tok, body, off, cmut })
    }
    /// A constant without a name, at `tok`. It gets its value in `finish_consts`.
    fn new_unnamed(&self, tok: u32, is_promoted: bool, np: u32) -> ConstId {
        self.g.new_const(Konst {
            name: if is_promoted { s::REF } else { s::UNDERSCORE },
            module: self.module,
            self_ty: Ty::NONE,
            tok,
            ty: Told::new(Ty::NONE),
            state: Told::new(ValueIs::Evaluating),
            kind: ConstKind::Const,
            unsaf: false,
            val: Told::new(0),
            obj: Told::new(0),
            scalar: Told::new(false),
            over: Told::new(false),
            holds: Told::new(Holds::NOTHING),
            import: ExternalBits::NONE,
            igt: 0,
            home: HomeBits::OWN,
            np,
            b0: BoundId::default(),
            nb: 0,
            vis: Told::new(ModId::TOP),
            tls: false,
        })
    }
    /// A promoted constant of type `ty` with the instructions that `write` makes, within an item with `np` parameters;
    /// and the arguments that it has here. Without parameters it has its value.
    pub(super) fn const_of_lowered(&mut self, np: u32, ty: Ty, write: impl FnOnce(&mut Body, u32)) -> (ConstId, Ty) {
        let (g, tok) = (self.g, self.p);
        let c = self.new_unnamed(tok, true, np);
        let mut b = Body::default();
        b.clear();
        b.lib = self.b.lib;
        write(&mut b, tok);
        let k = &g.consts[c];
        k.ty.set(ty);
        // Its calls get the types of their arguments in the form that whoever runs it reads.
        std::mem::swap(&mut self.b, &mut b);
        self.settle_calls();
        std::mem::swap(&mut self.b, &mut b);
        if np == 0 {
            crate::ceval::settle_value(g, c, &mut b, false, false);
        } else {
            b.settle(g);
            g.kbodies.row(c).set(b.keep(g));
        }
        k.state.set(ValueIs::Known);
        let args: Vec<Ty> = (0..np).map(Ty::param).collect();
        (c, self.intern_tuple(&args))
    }
    /// The place of a constant that was just read, for all parameters that are in scope.
    fn const_of_body(&mut self, new: IConst) -> E {
        let (c, ty) = (new.c, new.ty);
        self.iconsts.push(new);
        let args: Vec<Ty> = (0..self.g.consts[c].np).map(Ty::param).collect();
        let args = self.intern_tuple(&args);
        let r = self.raw(op::ACADDR, Mode::NONE, t::USIZE, c.bits(), args.bits());
        self.roots.push((r, ty));
        E::new(ty, L(r, 0))
    }
    /// Begins the body of a constant within the one that is being read.
    fn leave_body(&mut self, one: bool) -> Outer {
        use std::mem::{replace, take};
        let (nostruct, dr) = (one && self.nostruct, self.bdr);
        let mut inner = self.pool.pop().unwrap_or_default();
        inner.clear();
        let outer = Outer {
            b: replace(&mut self.b, inner),
            block_start: take(&mut self.block_start),
            last_call: take(&mut self.last_call),
            last_side: take(&mut self.last_side),
            dead: take(&mut self.dead),
            div: take(&mut self.div),
            nostruct: replace(&mut self.nostruct, nostruct),
            cmode: replace(&mut self.cmode, true),
            kctx: replace(&mut self.kctx, true),
            holes: self.holes,
            cold: replace(&mut self.cold, NONE),
            cmut: take(&mut self.cmut),
            ret: replace(&mut self.ret, Ty::NONE),
            rdst: replace(&mut self.rdst, ND),
            gret: replace(&mut self.gret, NOREF),
            loopstack: take(&mut self.loopstack),
            cx: take(&mut self.cx),
            tagc: replace(&mut self.tagc, NOTAG),
            bind_base: self.bind_base,
            incl: take(&mut self.incl),
            fast: take(&mut self.fast),
            vbase: self.vbase,
            dr: replace(&mut self.dr, dr),
            d: take(&mut self.d),
            about: self.other_body(),
        };
        self.whalf.0 = NOREF;
        self.d.el.0 = NOREF;
        if self.dr {
            self.reset_drops();
        }
        outer
    }
    /// Goes on with the body around it, and returns that of the constant.
    fn back_to(&mut self, outer: Outer) -> Body {
        let body = std::mem::replace(&mut self.b, outer.b);
        self.whalf.0 = NOREF;
        (self.block_start, self.last_call, self.last_side) = (outer.block_start, outer.last_call, outer.last_side);
        (self.dead, self.div, self.cold) = (outer.dead, outer.div, outer.cold);
        (self.nostruct, self.cmode, self.kctx) = (outer.nostruct, outer.cmode, outer.kctx);
        (self.holes, self.cmut) = (outer.holes, outer.cmut);
        (self.ret, self.rdst, self.gret) = (outer.ret, outer.rdst, outer.gret);
        (self.loopstack, self.cx) = (outer.loopstack, outer.cx);
        (self.tagc, self.bind_base) = (outer.tagc, outer.bind_base);
        self.this_body(outer.about);
        (self.incl, self.fast, self.vbase) = (outer.incl, outer.fast, outer.vbase);
        (self.dr, self.d) = (outer.dr, outer.d);
        body
    }
    /// Variables are not to be seen in a constant, macros are. Returns what their names stood for.
    fn hide_variables(&mut self) -> Vec<(u32, u32)> {
        let mac = self.g.nsym.peek();
        let mut hidden: Vec<(u32, u32)> = vec![];
        for i in 0..self.undo.len() {
            let name = self.undo[i].0;
            if name as usize != mac && !hidden.iter().any(|h| h.0 == name) {
                hidden.push((name, std::mem::replace(&mut self.scope[name as usize], 0)));
            }
        }
        hidden
    }
    /// An operator on numbers that are known overflows, in a constant.
    #[cold]
    #[inline(never)]
    pub(super) fn fails(&mut self, why: impl FnOnce(&Self) -> String) {
        if !self.prom {
            let m = why(self);
            self.err(m);
        }
        self.over = true;
    }
    /// Types are known now. Those outside of generic fns get their values, the others are kept for the instances.
    #[cold]
    #[inline(never)]
    pub(super) fn finish_consts(&mut self) {
        let g = self.g;
        for mut c in std::mem::take(&mut self.iconsts) {
            let ty = self.norm(c.ty, true);
            if ty.is_local() {
                fail(c.tok, "type annotations needed");
            }
            std::mem::swap(&mut self.b, &mut c.body);
            self.b.ltres = std::mem::take(&mut c.body.ltres);
            self.p = c.tok;
            self.unsolved();
            self.settle_calls();
            let k = &g.consts[c.c];
            k.ty.set(ty);
            if k.np != 0 {
                self.b.settle(g);
            }
            c.body.ltres = std::mem::take(&mut self.b.ltres);
            if k.np != 0 {
                g.kbodies.row(c.c).set(self.b.keep(g));
            }
            std::mem::swap(&mut self.b, &mut c.body);
            if k.np == 0 && !c.off {
                c.body.ltres.clone_from(&self.b.ltres);
                crate::ceval::settle_value(g, c.c, &mut c.body, c.cmut, self.opqs);
            }
            k.state.set(ValueIs::Known);
            self.pool.push(c.body);
        }
        crate::ceval::later(g);
    }
}
