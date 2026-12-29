//! async. An async block is a closure that can stop: its body is compiled like that of one, into the fn `Future::poll`
//! of its type, whose fields are the captures, the state, and what lives across an `.await`. Which locals these are is
//! read off the finished IR, which is then written out anew. See docs/design/async.md.
use super::*;

/// See `Fx::ready`.
pub(super) const DONE: u8 = 0;
const GIVE: u8 = 1;
const WAIT: u8 = 2;

impl Fx<'_> {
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
}
