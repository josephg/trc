//! `if`, `match`, loops, `return` and `?` in the flow of a body, and one type for what several branches give.
use super::*;

impl<'g> Fx<'g> {
    pub(super) fn ret_(&mut self, e: E) {
        if self.coro.out != Ty::NONE {
            return self.ready(coro::DONE, Some(e));
        }
        let rt = self.ret;
        let e = self.coerce(e, rt);
        if self.dr && self.clash(self.rdst, 0) {
            return self.ret_first(e);
        }
        self.ret1(e);
    }
    pub(super) fn ret1(&mut self, e: E) {
        let rt = self.ret;
        if self.incl {
            return self.clo_ret(e);
        }
        if self.gret != NOREF {
            let (d, p) = (self.rdst, self.gret);
            self.put(d, e);
            if self.far() && self.to_far(Inst::new(op::RETG, rt, d.p, p)) {
                self.ghost = false;
                return;
            }
            self.exit_to(0);
            self.u(d.p);
            self.u(p);
            self.raw(op::RETG, Mode::NONE, rt, d.p, p);
        } else if self.rdst.p != NOREF {
            let d = self.rdst;
            self.put(d, e);
            if self.far() && self.to_far(Inst::new(op::RET, t::UNIT, NOREF, NOREF)) {
                self.ghost = false;
                return;
            }
            self.exit_to(0);
            self.raw(op::RET, Mode::NONE, t::UNIT, NOREF, NOREF);
        } else {
            let e = self.rv(e);
            let (mut a, mut b) = match e.v() {
                S(a) => (a, NOREF),
                F(a, b) => (a, b),
                _ => (NOREF, NOREF),
            };
            if self.far() {
                (a, b) = self.far_gives(rt, matches!(e.v(), F(..)), a, b);
                if self.to_far(Inst { op: op::RET.into(), uses: 0, x: Mode::NONE, ty: t::UNIT, a, b }) {
                    self.ghost = false;
                    return;
                }
            }
            if rk(a) == TMP && self.b.insts[ri(a)].uses == 0 && self.b.insts[ri(a)].goes() == Goes::Open {
                self.b.insts[ri(a)].set_goes(Goes::Arg(0));
            }
            self.exit_to(0);
            if a != NOREF {
                self.u(a);
            }
            if b != NOREF {
                self.u(b);
            }
            self.raw(op::RET, Mode::NONE, t::UNIT, a, b);
        }
        (self.dead, self.ghost) = (true, false);
    }
    // ---- control flow
    pub(super) fn merge(&mut self, want: Ty, dst: Dst) -> Merge {
        // Two fresh locals: a scalar uses the first, a fat pointer both, an aggregate the first as memory.
        let hint = want;
        let want = if self.unsized_(want) || want.is_local() && self.is_var(want) {
            Ty::NONE
        } else {
            want
        };
        let at = Some(self.p);
        let (want, hint) = if want == Ty::NONE && !self.found_types.is_empty() {
            self.found_type(LateAt::Arms(self.p)).map_or((want, hint), |to| (to, to))
        } else {
            (want, hint)
        };
        if dst.p != NOREF || want == t::UNIT {
            return Merge {
                out: 0,
                back: true,
                code: true,
                ty: t::NEVER,
                want,
                hint,
                dst,
                slot: NOREF,
                any: false,
                mem: false,
                never: false,
                at,
            };
        }
        let l = self.newlocal(Ty::NONE, 0);
        self.newlocal(Ty::NONE, 0);
        Merge {
            out: 0,
            back: true,
            code: true,
            ty: t::NEVER,
            want,
            hint,
            dst: Dst { p: mk(ADDR, l), off: 0 },
            slot: l,
            any: false,
            mem: false,
            never: false,
            at,
        }
    }
    /// Goes over the generic arguments at the cursor, in the pattern at `from`: with `None::<u8>=x` to the `>=`, of
    /// which only the `=` is left then. Says whether there were some.
    pub(super) fn past_arguments(&mut self, from: u32) -> bool {
        let q = self.p;
        // Behind a name there is a `::` in front of them, and else it is no pattern: that is told by who reads it.
        if !matches!(self.t(), k::LT | k::SHL) || q != from && self.g.tok(q - 1).kind() == k::IDENT {
            return false;
        }
        self.p = self.g.skip_angles(q);
        if matches!(self.t(), k::GE | k::SHREQ) {
            self.eqp = self.p;
        }
        true
    }
    pub(super) fn skip_to(&mut self, t: u32) {
        let (from, mut path) = (self.p, false);
        loop {
            if self.past_arguments(from) && t == k::EQ && self.at_eq() {
                return;
            }
            let x = self.t();
            if x == t {
                return;
            }
            match x.kind() {
                k::LP | k::LB | k::LC => {
                    self.p += x.payload();
                }
                k::LT => path = true,
                k::COMMA if path => {}
                k::EOF | k::RC | k::SEMI | k::RP | k::RB | k::COMMA => self.no_pat(t, from),
                _ => {}
            }
            self.p += 1;
        }
    }
    /// The pattern at `from` is not followed by `t`.
    #[cold]
    fn no_pat(&self, t: u32, from: u32) -> ! {
        if t == k::COLON {
            let mut q = from;
            while matches!(self.g.tok(q), k::AND | k::ANDAND) || self.g.tok(q) == kw(s::MUT) {
                q += 1;
            }
            if self.g.tok(q).kind() != k::IDENT {
                fail(q, format!("expected parameter name, found {}", crate::wording::token(self.g, q)));
            }
            while self.g.tok(q + 1) == k::PATH {
                q += 2;
            }
            let found = crate::wording::token(self.g, q + 1);
            fail(q + 1, format!("expected one of `:`, `@`, or `|`, found {found}"));
        }
        fail(
            from,
            if t == kw(s::IN) {
                "missing `in` in `for` loop"
            } else {
                "expected `=` after the pattern"
            },
        )
    }
    /// Where fn `f` was being read when something was wrong that has no place of its own, such as the size of a type.
    #[cold]
    pub fn lost(&self, f: FnId) -> u32 {
        let x = &self.g.fns[f];
        if self.p >= crate::X0 {
            return self.p;
        }
        // What was read last is before the cursor.
        if x.has_body() && self.p > x.body() + 1 && self.p < x.body() + self.g.tok(x.body()).payload() {
            self.p - 1
        } else {
            x.sig
        }
    }
    // This and others that are `inline(never)`: within `primary` they make every expression take more stack.
    pub(super) fn enter_loop(&mut self, label: u32, want: Ty, dst: Dst, is_loop: bool) -> u32 {
        self.d.tail = u32::MAX;
        let id = self.b.loops.len() as u32;
        let p = self.pos();
        self.b.loops.push(LoopRange { start: p, end: 0, calls: 0 });
        self.loopstack.push(id);
        let head = self.label();
        if !self.dead {
            self.b.labels[head as usize].refs += 1;
            self.bind(head);
        }
        let (brk, cont) = (self.label(), if is_loop { head } else { self.label() });
        let m = if is_loop {
            self.merge(want, dst)
        } else {
            Merge {
                out: 0,
                back: true,
                code: true,
                ty: t::NEVER,
                want: t::UNIT,
                hint: t::UNIT,
                dst: ND,
                slot: NOREF,
                any: false,
                mem: false,
                never: false,
                at: None,
            }
        };
        self.room.cx.push(LoopCx {
            cond: false,
            due: self.due(),
            broken: false,
            label,
            brk,
            cont,
            res: E::new(t::NEVER, Unit),
            dst: m.dst,
            slot: m.slot,
            want: m.want,
            hint: m.hint,
            is_loop,
            mem: false,
            never: false,
        });
        head
    }
    pub(super) fn exit_loop(&mut self) -> LoopCx {
        let id = self.loopstack.pop().unwrap() as usize;
        self.b.loops[id].end = self.pos();
        self.b.loops[id].calls = self.b.ncalls;
        self.cx.pop().unwrap()
    }
}
