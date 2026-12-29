//! Calls: which arguments go where, and what the caller has to do before and after.
use super::*;

impl<'g> Fx<'g> {
    /// The same for a parameter with its type, in a list that ends at `end`.
    #[cold]
    #[inline(never)]
    pub(super) fn param_attrs(&mut self, end: u32) {
        let (q, r) = crate::collect::attrs(self.g, self.p);
        if matches!(self.g.tok(q).kind(), k::RP | k::COMMA) {
            fail(q, "expected something after this attribute");
        }
        if self.g.own(self.p) {
            crate::attr::of_param(self.g, self.p);
        }
        self.p = if !r.cut_out() { q } else { self.g.skip_field(q, end) };
    }

    // ---- calls
    /// May a value of type `t` have no size?
    pub(super) fn sizeless(&mut self, t: Ty) -> bool {
        self.unsized_(t) || self.may_open(t) && self.lacks_size(t)
    }
    /// Queues an argument passed by address, or a value of open type living at `p`.
    pub(super) fn push_mem(&mut self, p: Ref, ty: Ty) {
        if self.dr {
            self.part(ty, p, 0);
        }
        let t = if self.regs(ty) { ARGT | self.sh(ty).bits() } else { NONE };
        self.args.push((p, t));
    }
    pub(super) fn push_arg(&mut self, mut e: E) {
        if let L(p, o) | M(p, o) = e.v() {
            if self.is_open_ptr(e.ty()) {
                let p = self.addr(p, o);
                return self.push_mem(p, e.ty());
            }
        }
        // Operands on a wasm stack have a type, which a constant alone does not tell.
        if self.g.pw == 4 {
            if let S(a) = e.v() {
                if matches!(rk(a), IMM | BIG) {
                    let a = self.raw(op::CAST, Mode::NONE, e.ty(), a, e.ty().bits());
                    e.set_v(S(a));
                }
            }
        }
        let t0 = self.pos();
        match e.v() {
            S(a) => self.args.push((a, t0)),
            F(a, b) => {
                self.args.push((a, t0));
                self.args.push((b, t0));
            }
            _ => {}
        }
    }
    /// An error if the program gets to this fn: there is a vector in what goes to or from C for which it does not have
    /// the feature.
    pub(crate) fn c_vectors(&self, l: &[Ty], ret: Ty, tok: u32, call: bool) {
        let g = self.g;
        let near =
            |t: &Ty| mods(*t) == 0 && !t.is_prim() && !t.is_local() && matches!(g.itself(*t), Some(Tk::Struct(_)));
        if g.target.arch != crate::target::Arch::X64
            || !(near(&ret) || l.iter().any(near))
            || self.cur.is_none()
            || g.fns[self.cur.unwrap()].np != 0
            || g.in_lib(self.module)
        {
            return;
        }
        let Some((t, n)) = crate::cabi::lacking(g, l, ret, self.cur.unwrap()) else {
            return;
        };
        let msg = format!(
            "this function {} requires the `{n}` target feature, which is not enabled{}: `{}` is passed \
            in a vector register",
            if call { "call" } else { "definition" },
            if call { " in the caller" } else { "" },
            g.tyname(t)
        );
        let mut e = CompileError::new(tok, msg);
        g.blame(&mut e);
        g.unsure.lock().unwrap().push((CodeRef::of_fn(self.cur.unwrap()), e));
    }
    /// Emits a call with the arguments queued from `base` on. `any`: in the form that leaves register classes open.
    #[inline(always)]
    /// `how`: 1 if the types have to go along, 2 if a fat result is in memory, `CCALL`, `CHOICE`.
    pub(super) fn emit_call(&mut self, target: u32, ret: Ty, base: usize, dst: Dst, how: u32) -> E {
        if self.due() != 0 {
            self.take_args(base);
        }
        let c = if how & 2 != 0 { Cls::Agg } else { self.cls(ret) };
        let gret = c == Cls::Agg && self.regs(ret);
        let typed = how & 1 != 0 || gret || self.args[base..].iter().any(|a| a.1 >= ARGT && a.1 != NONE);
        let (mut sret, mut res) = (NOREF, Done);
        if gret {
            let d = self.memlocal(ret);
            sret = d.p;
            res = M(d.p, 0);
            self.u(sret);
        } else if how & 2 != 0 {
            let d = self.memlocal(ret);
            sret = d.p;
            res = L(d.p, 0);
            self.u(sret);
        } else if c == Cls::Agg {
            if dst.p != NOREF {
                sret = self.addr(dst.p, dst.off);
            } else {
                let d = self.memlocal(ret);
                sret = d.p;
                res = M(d.p, 0);
            }
            self.u(sret);
        }
        let x = self.b.extra.len() as u32;
        let n = self.args.len() - base;
        self.b
            .extra
            .extend([n as u32 | how & (CCALL | CHOICE | SIMDC | 15 << LEVEL) | if gret { GRET } else { 0 }, sret]);
        for i in 0..n {
            let (a, t0) = self.args[base + i];
            if t0 < ARGT {
                self.hz(a, t0);
            }
            if i < 8 && rk(a) == TMP && !typed {
                let e = &mut self.b.insts[ri(a)];
                if e.uses == 0 && e.goes() == Goes::Open {
                    e.set_goes(Goes::Arg(i as u32));
                }
            }
            self.u(a);
            self.b.extra.push(a);
        }
        if typed {
            for i in 0..n {
                let t = self.args[base + i].1;
                self.b.extra.push(if t < ARGT || t == NONE { NONE } else { t & !ARGT });
            }
        }
        self.args.truncate(base);
        self.b.max_args = self.b.max_args.max((if typed { 2 * n } else { n }) as u32);
        if self.g.lines {
            let i = self.pos();
            let q = match std::mem::take(&mut self.ln) {
                0 => self.st,
                q => q,
            };
            let q = self.parens(q);
            self.line(q, i);
        }
        let r = self.raw(if typed { op::CALLG } else { op::CALL }, Mode::NONE, ret, target, x);
        self.b.ncalls += 1;
        self.last_call = r;
        self.last_side = self.pos();
        // Nothing comes back, so what follows is no panic, only a trap: else each such call would lead to all that
        // panics need.
        if ret == t::NEVER {
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 1);
            (self.dead, self.div) = (true, true);
            return Self::never();
        }
        let v = match c {
            Cls::Unit => Unit,
            Cls::Scalar => S(r),
            Cls::Fat => F(r, self.raw(op::RET2, Mode::NONE, t::USIZE, r, 0)),
            Cls::Agg => res,
        };
        E::new(ret, v)
    }
    /// Is this body one of the library, or of another crate, which has been checked? Where the library does in
    /// constants what others may not, it says `rustc_do_not_const_check`.
    pub(super) fn of_lib(&self) -> bool {
        self.module < self.g.root.peek() || self.g.in_core(self.module) || crate::inside()
    }
    #[cold]
    pub(super) fn risky(&self, what: &str, tk: u32) {
        if self.uns || self.lnt.as_ref().is_some_and(|l| l.need()) || tk >= self.risk.0.get() {
            return;
        }
        if self.lnt.as_ref().is_some_and(|l| l.open) {
            self.g.lint.note(
                self.g,
                tk,
                crate::lint::l::unsafe_op_in_unsafe_fn,
                format!("{what} is unsafe and requires unsafe block"),
            );
            return;
        }
        self.risk.0.set(tk);
        self.risk
            .1
            .set(format!("{what} is unsafe and requires unsafe function or block"));
    }
}
