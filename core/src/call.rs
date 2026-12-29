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
    #[cold]
    pub(crate) fn miscalled(&mut self, open: u32, n: u32) -> ! {
        let (mut given, mut q, close) = (0, open + 1, open + self.g.tok(open).payload());
        while q < close {
            given += 1;
            // The commas between the bars of a closure do not count.
            if self.g.tok(q) == kw(s::MOVE) {
                q += 1;
            }
            if self.g.tok(q) == k::OR {
                q = (q + 1..close).find(|q| self.g.tok(*q) == k::OR).unwrap_or(q);
            }
            q = self.comma(q, close) + 1;
        }
        let name = self.callee_from(self.before(open));
        let what = if self.g.tok(self.before(name)) == k::DOT {
            "method"
        } else {
            self.kind_called(name, open)
        };
        let count = |n: u32| {
            if n == 1 {
                "1 argument".to_string()
            } else {
                format!("{n} arguments")
            }
        };
        let msg = format!(
            "this {what} takes {} but {} {} supplied",
            count(n),
            count(given),
            if given == 1 { "was" } else { "were" }
        );
        let of_value = self.g.tok(open - 1).kind() != k::IDENT || self.g.tok(name - 1) != k::DOT && self.is_local(name);
        let e = CompileError::new(name, msg).with_code(if of_value { 57 } else { 61 });
        self.with_arguments(e, open).raise()
    }
    /// Is the name at `q` that of a variable?
    #[cold]
    pub(super) fn is_local(&self, q: u32) -> bool {
        self.g.tok(q + 1) != k::PATH
            && self.g.tok(q).kind() == k::IDENT
            && self.scope.get(self.g.tok(q).payload() as usize).is_some_and(|v| *v != 0)
    }
    /// What the path from `start` to the `(` at `open` names: "struct", "enum variant" or "function".
    #[cold]
    fn kind_called(&self, start: u32, open: u32) -> &'static str {
        let g = self.g;
        if g.tok(open - 1).kind() != k::IDENT {
            return "function";
        }
        let name = g.tok(open - 1).payload();
        if start + 1 != open {
            let variant = g
                .all(&g.variants)
                .any(|i| g.variants[i].name == name && g.variants[i].kind == Form::Tuple);
            return if variant && g.name(name).starts_with(char::is_uppercase) {
                "enum variant"
            } else {
                "function"
            };
        }
        match dk(self.scoped(self.module, name, 1)) {
            d::CTOR => "struct",
            d::VARIANT => "enum variant",
            _ => "function",
        }
    }
    /// Where the path begins that ends at `q`.
    fn callee_from(&self, mut q: u32) -> u32 {
        loop {
            if matches!(self.g.tok(q), k::GT | k::SHR) {
                let mut deep = 0i32;
                let mut p = q;
                loop {
                    match self.g.tok(p).kind() {
                        k::GT => deep += 1,
                        k::SHR => deep += 2,
                        k::LT => deep -= 1,
                        k::SHL => deep -= 2,
                        k::SEMI | k::EOF | k::LC | k::RC => return q,
                        _ => {}
                    }
                    if deep <= 0 {
                        break;
                    }
                    p -= 1;
                }
                q = p;
            }
            if self.g.tok(self.before(q)) != k::PATH || self.g.tok(q - 1) == k::EOF {
                return q;
            }
            let end = self.before(self.before(q));
            if !matches!(self.g.tok(end).kind(), k::IDENT | k::KW | k::GT | k::SHR) {
                return q;
            }
            q = end;
        }
    }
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
    /// Calls `f`, with the type arguments at `gv` and the arguments queued from `base` on.
    pub(super) fn call_end(&mut self, f: FnId, base: usize, dst: Dst, gv: u32) -> E {
        let g = self.g;
        let fun = &g.fns[f];
        let ret = if fun.np != 0 || fun.opaques.is_some() {
            self.inst(fun.ret, gv)
        } else {
            fun.ret
        };
        let target = if fun.np == 0 {
            f.bits()
        } else {
            let a = self.b.gargs.len() as u32;
            for i in 0..fun.np as u32 {
                let v = self.ltl[(gv + i) as usize];
                self.b.gargs.push(v);
            }
            self.b.gcalls.push((f.into(), a, fun.np as u32));
            GENF | (self.b.gcalls.len() as u32 - 1)
        };
        let how = if fun.cabi {
            self.g.no_custom(fun, self.p - 1);
            CCALL | self.c_open(fun) as u32 | self.c_fats(fun, base, ret, gv)
        } else {
            0
        };
        // Which fn of a trait it is may only be known later.
        let track = self.g.loud && (fun.track || fun.home.as_trait().is_some());
        let e = self.emit_call(target, ret, base, dst, how);
        if track {
            let i = self.last_call;
            self.tell_at(i, if fun.track { pn::CALL } else { pn::MAY });
        }
        e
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
    fn c_fats(&mut self, fun: &Func, base: usize, ret: Ty, gv: u32) -> u32 {
        let l = self.g.list(fun.params);
        if !fun.win && (!ret.is_prim() || l.iter().any(|t| !t.is_prim())) {
            self.c_vectors(l, ret, self.p - 1, true);
        }
        if l.iter().any(|t| *t >= t::STR) {
            let l: Vec<Ty> = l
                .iter()
                .map(|t| {
                    let t = if fun.np != 0 { self.inst(*t, gv) } else { *t };
                    self.sh(t)
                })
                .collect();
            // What a method of a trait object is called with is looked at where that is known.
            let me = fun.has_self && fun.of_trait().is_some() && mods(l[0]) != 0 && {
                let i = self.der(l[0]).1;
                matches!(self.lk_any(i), Lt::Dyn(..))
            };
            self.fat_args(&l, base, me);
        }
        (mods(self.sh(ret)) != 0 && self.is_fat(ret)) as u32 * 2
    }
    /// The arguments queued from `base` on are for parameters of the types `l` of a C fn: pairs go to memory. `me`: but
    /// the first.
    pub(crate) fn fat_args(&mut self, l: &[Ty], base: usize, me: bool) {
        if !l.iter().skip(me as usize).any(|t| self.cls(*t) == Cls::Fat) {
            return;
        }
        if self.due() != 0 {
            self.take_args(base);
        }
        let old = self.args.split_off(base);
        let mut it = old.into_iter();
        for (i, t) in l.iter().enumerate() {
            match self.cls(*t) {
                Cls::Unit => {}
                Cls::Fat if i != 0 || !me => {
                    let (a, b) = (it.next().unwrap(), it.next().unwrap());
                    self.hz(a.0, a.1);
                    self.hz(b.0, b.1);
                    let d = self.memlocal(*t);
                    self.store(t::USIZE, d.p, d.off, a.0);
                    self.store(t::USIZE, d.p, d.off + self.g.pw, b.0);
                    self.args.push((d.p, NONE));
                }
                Cls::Fat => self.args.extend(it.by_ref().take(2)),
                _ => self.args.extend(it.next()),
            }
        }
        self.args.extend(it);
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
