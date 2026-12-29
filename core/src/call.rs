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
    /// The last name of what is called before the cursor, and where its path begins.
    #[cold]
    pub(crate) fn called(&self) -> (u32, u32) {
        let g = self.g;
        let close = (self.p - 1..self.p + 2).find(|q| g.tok(*q).kind() == k::RP).unwrap_or(self.p);
        let end = self.before(crate::attr::open_of(g, close));
        let start = self.callee_from(end);
        let mut last = end;
        while last > start && g.tok(last).kind() != k::IDENT
            || g.tok(last + 1) != k::PATH && last != end && last > start
        {
            last -= 1;
        }
        (g.tok(last).payload(), start)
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
    /// Calls `f` with the arguments queued from `base` on.
    pub(super) fn call_end(&mut self, f: FnId, base: usize, dst: Dst, gv: u32, want: Ty) -> E {
        let g = self.g;
        let fun = &g.fns[f];
        let ret = if fun.np != 0 || fun.opaques.is_some() {
            self.inst(fun.ret, gv)
        } else {
            fun.ret
        };
        self.call_fin(f, fun, ret, false, base, dst, gv, want)
    }
    #[inline(always)]
    fn call_fin(
        &mut self,
        f: FnId,
        fun: &Func,
        mut ret: Ty,
        obliged: bool,
        base: usize,
        dst: Dst,
        gv: u32,
        want: Ty,
    ) -> E {
        if self.kctx && (!fun.konst || !fun.home.is_own() || self.g.feat(Feature::ConstTraitImpl)) && !self.of_lib() {
            self.const_call(fun, gv);
        }
        if self.kctx
            && fun.konst
            && fun.home.is_own()
            && fun.inl & crate::collect::NEWFN != 0
            && f < self.g.base.fns
            && !self.of_lib()
        {
            self.const_stable(f);
        }
        if self.kctx && fun.konst && f >= self.g.base.fns && self.g.feat(Feature::StagedApi) && !self.of_lib() {
            self.const_exposed(f);
        }
        // The expected type is only a hint, so it comes last, for results nothing else determines.
        if fun.np != 0 {
            let mut obliged = obliged;
            // No fn returns the `dyn D` that a `&dyn D` around the call asks for.
            if want != Ty::NONE && self.is_var(ret) && !self.is_var(want) && !self.unsized_(want) {
                // The bounds come before it: `T: A<u8>` of the fn around, though an impl of `A<u16>` for every type
                // would fit.
                if self.tells(fun) {
                    if !obliged {
                        self.oblige_call(f, gv);
                        obliged = true;
                    }
                    self.rewatch();
                    self.poll(false);
                }
                if self.is_var(ret) {
                    self.hinted += 1;
                    self.unify(ret, want);
                }
            }
            if !fun.home.is_own() || fun.nb != 0 {
                if !obliged {
                    self.oblige_call(f, gv);
                }
                if !self.pending.is_empty() {
                    self.poll(false);
                    self.learn(ret);
                }
            } else if ret.is_local() && !self.pending.is_empty() {
                self.learn(ret);
            }
            ret = self.sh(ret);
        } else if fun.nb != 0 {
            self.oblige_call(f, gv);
        }
        if fun.unsaf && !self.uns {
            self.unsafe_call(f, fun, gv);
        }
        if let Some(l) = &mut self.room.lnt {
            l.call(self.g, f, self.room.p - 1);
            self.advise_call(f.into(), fun, gv);
        }
        if fun.inl & crate::inline::LOOK != 0 {
            self.looked(fun, base, gv);
        }
        if (f) < NBF.into()
            || fun.home.as_trait() == Some(DROP)
                && !(if self.g.in_core(self.module) {
                    self.trown == Some(DROP)
                } else {
                    self.of_lib()
                })
            || fun.home.as_trait() == Some(CLONE) && self.g.traits[CLONE].f0 == f
        {
            if fun.home.as_trait() == Some(DROP) {
                self.explicit_drop();
            }
            return self.clone_(base, ret, dst);
        }
        if fun.intr != 0 {
            if let Some(e) = self.intrinsic(fun, ret, base, gv) {
                return if fun.intr == intr::TRANSMUTE && (self.ub || self.cmode) {
                    self.enum_ok(e, ND, gv)
                } else {
                    e
                };
            }
            if !fun.has_body() && !self.has_simd(fun) {
                return self.no_body(fun, ret, base);
            }
        }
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
        } else if fun.intr == intr::OTHER && self.g.in_vectors(fun) {
            SIMDC | self.level()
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
        // A program can declare one without its two types.
        if fun.intr == intr::TRANSMUTE && fun.np > 1 && (self.ub || self.cmode) {
            return self.enum_ok(e, dst, gv);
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
    #[cold]
    pub(super) fn flat(&self, t: Ty) -> bool {
        let t = self.norm(t, false);
        !t.is_local() && !self.g.hasp(t) && !self.g.hasc(t) && self.g.flat(t)
    }
    /// Calls `clone`, or copies the bits where that is all it does.
    #[inline(never)]
    pub(super) fn clone_(&mut self, base: usize, ty: Ty, dst: Dst) -> E {
        if self.g.hc.peek() && !self.flat(ty) {
            self.room.b.gcalls.push((FCLONE.into(), self.room.b.gargs.len() as u32, 1));
            self.b.gargs.push(ty);
            return self.emit_call(GENF | (self.b.gcalls.len() as u32 - 1), ty, base, dst, 0);
        }
        let (p, t0) = self.args[base];
        self.args.truncate(base);
        self.hz(p, t0);
        let e = self.pre0::<false>(E::new(ty, L(p, 0)));
        if let M(..) = e.v() {
            let d = self.memlocal(ty);
            self.put(d, e);
            if self.incl {
                self.peek_at(None);
            }
            return E::new(ty, M(d.p, 0));
        }
        if self.incl {
            self.peek_at(None);
        }
        e
    }
    /// Is this behind something that never ends, so that rustc does not look either? What is in `if false` it does look
    /// at.
    pub(crate) fn past(&self) -> bool {
        self.dead && self.div
    }
    /// Is this body one of the library, or of another crate, which has been checked? Where the library does in
    /// constants what others may not, it says `rustc_do_not_const_check`.
    pub(super) fn of_lib(&self) -> bool {
        self.module < self.g.root.peek() || self.g.in_core(self.module) || crate::inside()
    }
    /// May a constant call `fun`? One of a trait if the impl is `const`, which may show only when it runs. It may call
    /// anything behind a `return`.
    #[cold]
    pub(super) fn const_call(&mut self, fun: &Func, gv: u32) {
        let g = self.g;
        if self.past() {
            return;
        }
        if matches!(fun.intr, intr::TYPE_NAME | intr::VARIANTS) {
            return;
        } // `rustc_comptime`
        if !fun.konst {
            if fun.home.is_impl() && g.in_core(fun.module) && self.ctraits() {
                return;
            }
            self.non_const(fun);
        }
        if g.feat(Feature::ConstTraitImpl) {
            self.ccall(fun, gv);
        }
        let Some(tr) = fun.of_trait() else { return };
        if !self.ctraits() && g.in_core(fun.module) {
            self.non_const(fun);
        }
        let np = g.traits[tr].np;
        let l = self.ltl[gv as usize..(gv + np) as usize].to_vec();
        let args = if np == 1 { l[0] } else { self.tuple(&l) };
        if self.plain_impl(tr, args) {
            self.non_const(fun);
        }
    }
    /// Rejects a call in a constant of the library's fn `f` if that is `const` only with a feature.
    #[cold]
    #[inline(never)]
    fn const_stable(&self, f: FnId) {
        if self.past()
            || !self.asked_once(f.def(), NEWCONST, || crate::collect::const_unstable(self.g, f, self.p))
            || !crate::collect::by_hand(self.g, self.p - 1)
        {
            return;
        }
        fail(self.p - 1, format!("`{}` is not yet stable as a const fn", self.g.name(self.g.fns[f].name)));
    }
    /// In a crate that has `staged_api`: rejects a call of fn `f`, which is `const` only with a feature, in one that
    /// says of itself that it is so without. That this crate has the feature does not help those who call that one.
    #[cold]
    #[inline(never)]
    fn const_exposed(&self, f: FnId) {
        let Some(caller) = self.cur.filter(|_| !self.past()) else {
            return;
        };
        if let Some(feature) = crate::collect::exposes(self.g, caller, f) {
            fail(
                self.p - 1,
                format!(
                    "const function that might be (indirectly) exposed to stable cannot use `#[feature({feature})]`"
                ),
            );
        }
    }
    /// Is the impl of `tr` for `args` not `const`?
    fn plain_impl(&mut self, tr: TraitId, args: Ty) -> bool {
        let (old, n) = (
            std::mem::replace(&mut self.spec, true),
            (self.ltl.len(), self.lt.len(), self.env.len(), self.seenp.len()),
        );
        self.fuel = FUEL;
        let p = self.select(tr, args, 0);
        self.spec = old;
        self.ltl.truncate(n.0);
        self.cut_lt(n.1);
        self.cut_env(n.2);
        self.seenp.truncate(n.3);
        matches!(p, Pick::Impl(i, _) if !self.g.timpls[i].konst)
    }
    /// The comparison of an `a` with a `b` in a constant of a crate with const traits: do the impls allow that?
    #[cold]
    pub(crate) fn const_cmp(&mut self, tr: TraitId, a: Ty, b: Ty) {
        let g = self.g;
        let std = g.names.get(ModId::TOP, s::STD).ty;
        if self.past() || !g.own(self.p) || self.of_lib() || dk(std) == d::MOD && ModId::of(std) == g.core.peek().first
        {
            return;
        }
        let args = self.tuple(&[a, b]);
        if !self.cholds(self.cur.is_none(), tr.into(), args, 0) {
            let (t, n) = (self.tn(a), g.name(g.traits[tr].name));
            fail(self.sign_at(tr, self.p - 1), format!("the trait bound `{t}: const {n}` is not satisfied"));
        }
    }
    #[cold]
    fn non_const(&self, f: &Func) -> ! {
        let g = self.g;
        let (kind, of) = match f.of_trait() {
            _ if f.home.is_impl() => ("method", format!("<{} as {}>::", self.tn(f.self_ty), self.trait_of(f))),
            Some(t) => ("associated function", format!("{}::", g.name(g.traits[t].name))),
            None if f.self_ty == Ty::NONE => ("function", String::new()),
            None => (if f.has_self { "method" } else { "associated function" }, format!("{}::", self.tn(f.self_ty))),
        };
        let place = self.const_context();
        let start = crate::attr::start_of(g, self.p);
        fail(start, format!("cannot call non-const {kind} `{of}{}` in {place}", g.name(f.name)))
    }
    #[cold]
    pub(super) fn trait_of(&self, f: &Func) -> &str {
        self.g.name(self.g.traits[self.g.timpls[f.home.expect_impl()].tr].name)
    }
    /// "constants", "statics" or "constant functions"
    #[cold]
    pub(crate) fn const_context(&self) -> &'static str {
        crate::wording::const_context(self.g, self.p - 1, self.cur.is_some())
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
    /// Is what has just been called a variable?
    fn calls_variable(&self) -> bool {
        let callee = self.g.tok(crate::attr::start_of(self.g, self.p));
        callee.kind() == k::IDENT && self.scope[callee.payload() as usize] != 0
    }
    #[cold]
    fn unsafe_call(&mut self, f: FnId, fun: &Func, gv: u32) {
        if self.lnt.is_some() && self.calls_variable() {
            // Its arguments are a matter of where it was named.
            let ret = self.inst(fun.ret, gv);
            self.note_risk(self.p - 1, fallen::Kind::Call, ret);
        } else if self.lnt.is_some() {
            for i in gv..gv + fun.np as u32 {
                self.note_risk(self.p - 1, fallen::Kind::Call, self.ltl[i as usize]);
            }
        }
        // `std::env::set_var` became unsafe with an edition.
        if !fun.feat
            && f < self.g.base.fns
            && self.g.edition_of(self.p - 1) < "2024"
            && crate::collect::fn_attr(self.g, f, "rustc_deprecated_safe_2024").is_some()
        {
            if let Some(l) = &self.lnt {
                if !l.need() {
                    self.safe_before(fun);
                }
            }
            return;
        }
        if !fun.feat {
            self.risky(&format!("call to unsafe function `{}`", self.g.name(fun.name)), self.p - 1);
        } else if !self.g.has_features(f, self.cur) {
            self.risky(&format!("call to function `{}` with `#[target_feature]`", self.g.name(fun.name)), self.p - 1);
        }
    }
    #[cold]
    fn explicit_drop(&self) -> ! {
        fail(self.p - 1, "explicit use of destructor method")
    }
}
