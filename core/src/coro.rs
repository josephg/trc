//! async. An async block is a closure that can stop: its body is compiled like that of one, into the fn `Future::poll`
//! of its type, whose fields are the captures, the state, and what lives across an `.await`. Which locals these are is
//! read off the finished IR, which is then written out anew. See docs/design/async.md.
use super::*;

/// States: not begun, 1: done, a panic went through it, and from here on at the `.await`s.
pub const PANICKED: u32 = 2;
/// See `Fx::ready`.
pub(super) const DONE: u8 = 0;
const GIVE: u8 = 1;
const WAIT: u8 = 2;

impl Fx<'_> {
    /// `&mut Context<'_>`.
    fn context(&mut self, tk: u32) -> Ty {
        let t = self.g.adts[self.lang_adt(La::CONTEXT)].ty;
        let t = self.apply(tk, t, &[]);
        self.ptr_to(t, MUTREF)
    }
    /// What a call that lets it go on returns.
    fn flow_ret(&mut self, kind: CloKind, yt: Ty, out: Ty) -> Ty {
        let (la, l) = match kind {
            CloKind::Async => (La::POLL, vec![out]),
            CloKind::Gen => (La::OPTION, vec![yt]),
            CloKind::AsyncGen => (La::POLL, vec![self.flow_ret(CloKind::Gen, yt, out)]),
            _ => (La::COSTATE, vec![yt, out]),
        };
        let t = self.g.adts[self.lang_adt(la)].ty;
        self.apply(self.p, t, &l)
    }
    /// The one place in the body of a coroutine for what its calls return, of type `ty`: where the caller wants it, if
    /// the type is known to go by address.
    fn return_room(&mut self, ty: Ty) -> Dst {
        if self.coro.room.p == NOREF {
            let ty = self.sh(ty);
            self.coro.room = if !ty.is_local() && self.cls(ty) == Cls::Agg && !self.regs(ty) {
                Dst { p: self.b.sret, off: 0 }
            } else {
                self.memlocal(ty)
            };
        }
        self.coro.room
    }
    /// Variant `k` of `la`, an enum of type `ty`, with `e` in it, at `dst`.
    fn made(&mut self, la: La, k: u32, ty: Ty, e: Option<E>, dst: Dst) -> E {
        let v0 = self.g.adts[self.lang_adt(la)].variants.nth(k);
        let (d, v) = self.aggdst(ty, dst);
        if let Some(e) = e {
            let (_, p, o) = self.fplace(ty, d.p, d.off, self.g.variants[v0].fields);
            self.put(Dst { p, off: o }, e);
        }
        self.tag(v0.def(), d, ty);
        E::new(ty, v)
    }
    /// The body returns because it is done, with `e` as its value, because it gives (`GIVE`) `e`, or because it waits
    /// or is dropped.
    #[cold]
    #[inline(never)]
    pub(super) fn ready(&mut self, how: u8, e: Option<E>) {
        let (kind, yt, out) = (self.coro.kind, self.coro.yt, self.coro.out);
        let pt = self.flow_ret(kind, yt, out);
        let e = e.map(|e| self.coerce(e, if how == GIVE { yt } else { out }));
        // Not over what the end of the body has yet to drop.
        let room = self.return_room(pt);
        let dst = if self.dr && self.clash(room, 0) { ND } else { room };
        let r = match kind {
            CloKind::Async => self.made(La::POLL, (how != DONE) as u32, pt, e, dst),
            CloKind::Gen => self.made(La::OPTION, (how == GIVE) as u32, pt, e.filter(|_| how == GIVE), dst),
            CloKind::AsyncGen if how == WAIT => self.made(La::POLL, 1, pt, None, dst),
            CloKind::AsyncGen => {
                let t = self.flow_ret(CloKind::Gen, yt, out);
                let e = self.made(La::OPTION, (how == GIVE) as u32, t, e.filter(|_| how == GIVE), ND);
                self.made(La::POLL, 0, pt, Some(e), dst)
            }
            _ => self.made(La::COSTATE, (how != GIVE) as u32, pt, e, dst),
        };
        // In a local that is the room it is not where the caller wants it yet.
        let v = match r.v() {
            Done if rk(dst.p) == ADDR => M(dst.p, 0),
            v => v,
        };
        let ret = std::mem::replace(&mut self.ret, pt);
        self.clo_ret(E::new(pt, v));
        self.ret = ret;
    }
    /// The place `v` is no longer needed.
    pub(super) fn out_of_scope(&mut self, v: V) {
        let l = match v {
            L(p, 0) if rk(p) == ADDR => ri(p) as u32,
            Var(l) => l,
            _ => return,
        };
        let p = self.pos();
        self.coro.ends.push((l, p));
    }
    #[cold]
    pub(super) fn scope_ends(&mut self, mark: usize) {
        for i in mark..self.undo.len() {
            if self.undo[i].0 as usize == self.g.nsym.peek() {
                continue;
            }
            let v = self.scope[self.undo[i].0 as usize];
            for v in [v, self.undo[i].1] {
                if v > self.vbase && (i == mark || v != self.undo[i].1) {
                    let v = self.vars[v as usize - 1].v();
                    if !matches!(v, L(p, _) if self.coro.kept.contains(&(ri(p) as u32))) {
                        self.out_of_scope(v);
                    }
                }
            }
        }
    }
    /// The body of `FCORO`: what drops the future of type `t` at an address.
    #[cold]
    pub fn drop_coro(&mut self, t: Ty) {
        self.retry(|s| s.drop_coro_(t))
    }
    fn drop_coro_(&mut self, t: Ty) {
        let g = self.g;
        self.reset();
        self.fast = crate::load::X0;
        (self.inbody, self.uns, self.gener, self.openp, self.p) = (true, true, false, 0, 0);
        (self.ret, self.b.ret, self.b.cabi) = (t::UNIT, t::UNIT, false);
        let l = self.newlocal(t::USIZE, 0);
        self.b.params.push(l);
        let p = mk(LOC, l);
        let (c, args) = g.coro(t).unwrap();
        let c = g.clos[c].clone();
        let n = c.st.peek();
        let sty = g.list(c.caps.peek())[n as usize];
        let f = self.e1(op::FIELD, t, p, n);
        let st = self.load(sty, f, 0);
        let r = self.newlocal(sty, 0);
        self.set(r, st);
        let (begun, end) = (self.label(), self.label());
        let z = self.imm(0);
        let e = self.e2(op::EQ, sty, mk(LOC, r), z);
        self.br(false, e, begun);
        // If the drop of one panics, the others go too.
        let m = self.due();
        let l: Vec<(Ty, Ref)> = g
            .drop_fields(t)
            .into_iter()
            .filter(|f| f.1 < n)
            .map(|(_, i, ty)| (ty, self.e1(op::FIELD, t, p, i)))
            .collect();
        for &(ty, f) in l.iter().rev() {
            self.owe(ty, f);
        }
        self.leave(m);
        self.lent_end(t, p);
        self.jmp(end);
        self.bind(begun);
        // The way of a panic drops what the body holds, but not the closure that called it.
        if g.unwinds && g.room(t).is_some() {
            let other = self.label();
            let x = self.imm(PANICKED as i64);
            let c = self.e2(op::EQ, t::U8, mk(LOC, r), x);
            self.br(false, c, other);
            self.lent_end(t, p);
            self.jmp(end);
            self.bind(other);
        }
        let last = self.imm(PANICKED as i64);
        let e = self.e2(op::LE, sty, mk(LOC, r), last);
        self.br(true, e, end);
        if c.kind.peek() == CloKind::Gen || c.kind.peek().is_coroutine() {
            let high = self.imm(if sty == t::U16 { 1 << 15 } else { 1 << 7 });
            let v = self.e2(op::OR, sty, mk(LOC, r), high);
            let f = self.e1(op::FIELD, t, p, n);
            self.store(sty, f, 0, v);
        }
        let pin = g.adts[self.lang_adt(La::PIN)];
        let to = self.ptr_to(t, MUTREF);
        if c.kind.peek() == CloKind::Gen {
            let base = self.args.len();
            self.push_val(E::new(to, S(p)));
            self.call_tr(self.lang_tr(La::ITERATOR), 0, &[t], base, ND, Ty::NONE);
            self.bind(end);
            self.ret_(E::new(t::UNIT, Unit));
            return self.finish();
        }
        let pt = self.apply(0, pin.ty, &[to]);
        let (d, v) = self.aggdst(pt, ND);
        let (_, q, o) = self.fplace(pt, d.p, d.off, pin.fields);
        self.put(Dst { p: q, off: o }, E::new(to, S(p)));
        let base = self.args.len();
        self.push_val(E::new(pt, v));
        if c.kind.peek().is_coroutine() {
            // It does not look at what it is given.
            let r = g.subst(g.pair(c.params.peek()).1, g.tuple_of(args));
            let d = self.memlocal(r);
            let e = match self.cls(r) {
                Cls::Unit => E::new(r, Unit),
                Cls::Agg => E::new(r, M(d.p, 0)),
                _ => self.rv(E::new(r, L(d.p, 0))),
            };
            self.push_val(e);
            self.call_tr(self.lang_tr(La::COROUTINE), 0, &[t, r], base, ND, Ty::NONE);
        } else {
            let (z, ct) = (self.imm(0), self.context(0));
            self.push_arg(E::new(ct, S(z)));
            // If that panics, the state says so and the closure is still there: once more from the start.
            let m = self.due();
            if g.unwinds && g.room(t).is_some() {
                self.owe(t, p);
            }
            self.call_tr(self.lang_tr(G::flow_tr(c.kind.peek())), 0, &[t], base, ND, Ty::NONE);
            self.forget(m);
        }
        self.bind(end);
        self.ret_(E::new(t::UNIT, Unit));
        self.finish();
    }

    /// Is this the body of a coroutine, and no closure in it?
    pub fn in_coroutine(&self) -> bool {
        self.coro.out != Ty::NONE
    }
    // ------------------------------------------------------------ async closures `async move |x| b` is `move |x| async
    // { b }` with `x` moved into the block. If the block uses up what the closure holds, that is moved into it too, and
    // the closure is `FnOnce`. Else the future has references to the closure, which must stay where it is. But a call
    // by value gives the closure away: `FONCE` moves it into the future, where there is room for it, and when that
    // begins, and does not move any more, its references are set right.
    /// Calls `f` for the future that this body is.
    #[cold]
    pub(super) fn lent_call(&mut self, f: FnId) {
        self.room.coro.own.push(self.room.b.gargs.len() as u32);
        self.meta_call(f, t::UNIT, &[mk(LOC, 0)], t::UNIT);
    }
    /// Room for the closure in the future of type `t` at `p`: the address of where the closure was, the type of the
    /// closure, and the closure's address.
    fn lent_room(&mut self, t: Ty, p: Ref) -> Option<(Ref, Ty, Ref)> {
        let (c, o) = self.g.room(t)?;
        let n = self.g.clos[self.g.coro(t).unwrap().0].caps.peek().len();
        let r = self.e1(op::FIELD, t, p, n);
        Some((r, c, self.e1(op::PADD, t::USIZE, r, o)))
    }
    /// The closure of type `c` at `me` was called by value, and its future of type `t` is at `to`.
    #[cold]
    pub(super) fn keep(&mut self, me: Ref, c: Ty, to: Dst, t: Ty) {
        if self.dead {
            return;
        }
        let q = self.addr(to.p, to.off);
        let (r, _, to) = self.lent_room(t, q).unwrap();
        self.store(t::USIZE, r, 0, me);
        self.copy(c, to, 0, me, 0);
    }
    /// Drops the closure in the future of type `t` at `p`, if there is one.
    fn lent_end(&mut self, t: Ty, p: Ref) {
        let Some((r, c, q)) = self.lent_room(t, p) else { return };
        let no = self.label();
        let (b, z) = (self.load(t::USIZE, r, 0), self.imm(0));
        let x = self.e2(op::NE, t::USIZE, b, z);
        self.br(false, x, no);
        // First, as this may panic, and then the future is dropped.
        let z = self.imm(0);
        self.store(t::USIZE, r, 0, z);
        self.drop_now(c, q);
        self.bind(no);
    }
    /// The body of `FBEGIN` and `FEND` for a future of type `t`.
    #[cold]
    pub fn lent_shim(&mut self, f: FnId, t: Ty) {
        self.retry(|s| s.lent_body(f, t))
    }
    fn lent_body(&mut self, f: FnId, t: Ty) {
        let g = self.g;
        self.reset();
        self.fast = crate::load::X0;
        (self.inbody, self.uns, self.gener, self.openp, self.p) = (true, true, false, 0, 0);
        (self.ret, self.b.ret, self.b.cabi) = (t::UNIT, t::UNIT, false);
        let l = self.newlocal(t::USIZE, 0);
        self.b.params.push(l);
        let p = mk(LOC, l);
        if f == FEND {
            self.lent_end(t, p);
        } else if let Some((r, _, to)) = self.lent_room(t, p) {
            let (c, a) = g.coro(t).unwrap();
            let c = &g.clos[c];
            let no = self.label();
            let (b, z) = (self.load(t::USIZE, r, 0), self.imm(0));
            let x = self.e2(op::NE, t::USIZE, b, z);
            self.br(false, x, no);
            // All its references into where the closure was. That to a part is to where the variable would begin, so it
            // may lie outside.
            for i in 0..c.st.peek() {
                let y = g.subst(g.list(c.caps.peek())[i as usize], g.tuple_of(a));
                if y.base() != t::NEVER || mods(y) == 0 {
                    continue;
                }
                let f = self.e1(op::FIELD, t, p, i);
                let (v, b) = (self.load(t::USIZE, f, 0), self.load(t::USIZE, r, 0));
                let d = self.e2(op::WSUB, t::USIZE, v, b);
                let v = self.e2(op::WADD, t::USIZE, to, d);
                self.store(t::USIZE, f, 0, v);
            }
            self.bind(no);
        }
        self.ret_(E::new(t::UNIT, Unit));
        self.finish();
    }
}
