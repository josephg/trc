//! The bodies of fns and of constants, from the parameters to the end.
use super::*;

impl<'g> Fx<'g> {
    /// What item belongs to: `Func::home`.
    pub(super) fn scope_item(&mut self, of: HomeBits) {
        self.used = true;
        match of.get() {
            Home::Own => {}
            Home::Trait(tr) => self.trown = Some(tr),
            Home::Impl(im) => {
                let im = &self.g.timpls[im];
                (self.own, self.owna) = (Some(im.tr), im.args);
            }
        }
    }
    pub fn enter_trait(&mut self, id: TraitId, t: &Trait) {
        self.reset();
        (self.module, self.self_ty) = (t.module, Ty::NONE);
        self.used = true;
        self.generics(t.gt, 0, true);
        (self.trown, self.pl, self.wh, self.supq) =
            (Some(id), t.gt, self.g.find_where(t.tok), if self.g.tok(t.tok) == k::COLON { t.tok + 1 } else { 0 });
    }
    /// The bounds in an impl's header, and its trait if known.
    pub fn enter_impl(&mut self, im: &Impl, tr: Option<TraitId>, args: Ty) {
        self.used = true;
        (self.own, self.owna, self.pl, self.wh) = (tr, args, im.gt, self.g.find_where(im.for_tok.max(im.ty_tok)));
    }
    pub fn enter_adt(&mut self, a: &Adt) {
        self.reset();
        self.used = true;
        let me = if a.np == 0 {
            a.ty
        } else {
            self.g
                .intern_app(self.adt_of(a.ty).unwrap(), &(0..a.np).map(|i| Ty::param(i)).collect::<Vec<Ty>>())
        };
        (self.module, self.self_ty, self.pl, self.wh) = (a.module, me, a.gt, a.wh);
        self.generics(a.gt, 0, false);
    }
    /// Enters the scope of a const, with the cursor after its name.
    /// Forgets the code that blocks in a constant's type left: local 0 is to be its value.
    pub fn no_code(&mut self) {
        if !self.b.locals.is_empty() || !self.b.insts.is_empty() {
            self.b.clear();
            self.marks.clear();
            if self.dr {
                self.reset_drops();
            }
        }
    }
    pub fn enter_const(&mut self, c: &Konst) {
        self.reset();
        self.inbody = true;
        // As for fns of an image: the same code whatever the program has.
        if crate::pre::Reading::of().is_some() {
            self.drops_on();
        }
        (self.p, self.module, self.self_ty, self.inner) = (c.tok, c.module, c.self_ty, true);
        if c.np == 0 && c.home.is_own() {
            return;
        }
        let tr = c.home.as_trait();
        self.gener = true;
        if c.np != 0 {
            self.generics(c.igt, 0, tr.is_some());
        }
        self.scope_item(c.home);
        if let Some(tr) = tr {
            let args = self.identity(tr);
            self.assume(Bound { tr: tr.into(), args });
        }
        self.assume_all(self.g.bounds.slice(c.b0, c.nb as usize));
    }
    /// Checks the type of a const of a trait impl.
    pub fn check_const(&mut self, c: ConstId) {
        let g = self.g;
        let k = g.consts[c].clone();
        if !k.home.is_impl() {
            return;
        }
        let im = g.timpls[k.home.expect_impl()];
        self.enter_const(&k);
        let tk = &g.consts[ConstId::of(g.names.get(Owner::of_trait(im.tr), k.name).val)];
        let want = self.nz(g.subst(tk.ty.peek(), g.trargs(im.tr, &im.args)));
        if want != k.ty.peek() && !g.but_marks(want, k.ty.peek()) {
            CompileError::new(
                k.tok,
                format!("implemented const `{}` has an incompatible type for trait", g.name(k.name)),
            )
            .label(g.mismatch_label(want, k.ty.peek()))
            .raise();
        }
    }
    /// Compiles a body to IR in `self.b`.
    pub fn func(&mut self, f: FnId) {
        let mut at = if *slice::SUM && f >= self.g.base.fns { slice::ticks() } else { 0 };
        self.read_body(f);
        if at != 0 {
            slice::lap(&mut at, 17);
            slice::part(18, 1);
        }
        if self.g.fns[f].np != 0 {
            crate::glob::GENERIC.set(false);
        }
    }
    /// The same, but what is read next still counts as in a generic body, if this was one.
    pub fn read_body(&mut self, f: FnId) {
        crate::wanted::note(self.g, f, crate::wanted::Why::Read);
        let _reading = if f < self.g.base.fns {
            Some(crate::pre::Reading::body(
                f.bits(),
                if self.thunk {
                    4
                } else {
                    self.wide as u32 | (self.cread as u32) << 1
                },
            ))
        } else {
            None
        };
        crate::glob::GENERIC.set(self.g.fns[f].np != 0);
        let _asked = opaque::Asked::none();
        let noted = crate::lint::OfBody::begin();
        self.retry(|s| {
            if s.g.fns[f].opaques.is_none() {
                s.func_(f.into());
                s.asked_in_vain(f.into());
            } else {
                s.uncover(f);
                while s.asked_in_vain(f.into()) {
                    s.fresh_start();
                    s.uncover(f);
                }
            }
        });
        noted.keep(self.g);
    }
    pub(crate) fn func_(&mut self, f: FnId) {
        self.strict = false;
        self.safe = false;
        self.unfat();
        self.func1(f);
        if self.guess {
            let safe = self.need_safe;
            self.strict = true;
            self.func1(f);
            self.strict = false;
            if !safe {
                self.func1(f);
            }
            self.need_safe |= safe;
        }
        if self.need_safe {
            self.safe = true;
            self.func1(f);
        }
        self.settle_fat((), |s| s.func1(f));
        self.safe = false;
    }
    /// Where the result and the parameters of the body will be.
    #[inline(always)]
    pub(crate) fn params(&mut self, ptys: &[Ty], fret: Ty, cabi: bool) -> Vec<V> {
        if self.cls(fret) == Cls::Agg || cabi && self.is_fat(fret) {
            let l = self.newlocal(t::USIZE, 0);
            self.b.sret = mk(LOC, l);
            self.rdst = Dst { p: self.b.sret, off: 0 };
            if cabi || self.regs(fret) {
                self.gret = self.b.sret;
                self.rdst = self.memlocal(fret);
            }
        }
        // First give every parameter its registers, then bind patterns.
        let mut pls = std::mem::take(&mut self.pls);
        pls.clear();
        for &ty in ptys {
            if self.unsz && self.unsized_(ty) {
                let v = self.unsized_param(ty);
                pls.push(v);
                continue;
            }
            let v = match self.cls(ty) {
                Cls::Unit => {
                    if self.b.win {
                        let l = self.newlocal(ty, 0);
                        self.b.params.push(l);
                    } // it takes a place

                    Unit
                }
                Cls::Agg | Cls::Fat if cabi => {
                    let d = self.memlocal(ty);
                    self.b.params.push(ri(d.p) as u32);
                    L(d.p, 0)
                }
                Cls::Scalar => {
                    let l = self.newlocal(ty, 0);
                    self.b.params.push(l);
                    Var(l)
                }
                Cls::Fat => {
                    let l = self.newlocal(t::USIZE, 0);
                    self.newlocal(t::USIZE, 0);
                    self.b.params.extend([l, l + 1]);
                    Var(l)
                }
                Cls::Agg if self.regs(ty) => {
                    let d = self.memlocal(ty);
                    self.reg_param(ty, ri(d.p) as u32);
                    L(d.p, 0)
                }
                Cls::Agg => {
                    let l = self.newlocal(t::USIZE, OWNED);
                    self.b.params.push(l);
                    L(mk(LOC, l), 0)
                }
            };
            pls.push(v);
        }
        pls
    }
    /// A parameter without a size: two locals lead to where it is.
    #[cold]
    pub(super) fn unsized_param(&mut self, ty: Ty) -> V {
        let l = self.newlocal(t::USIZE, 0);
        self.newlocal(t::USIZE, 0);
        self.b.params.extend([l, l + 1]);
        if self.nd(ty) && self.p != 0 {
            fail(self.p, "unsupported: a parameter without a size that needs drop");
        }
        F(mk(LOC, l), mk(LOC, l + 1))
    }
    /// The parameter in memory local `l` arrives in registers, as far as is known.
    pub(crate) fn reg_param(&mut self, ty: Ty, l: u32) {
        let t = self.moves(ty);
        if t == Ty::NONE {
            self.b.params.push(l | PARAMT);
        } else if self.g.is_fat(t) {
            self.b.params.extend([l | PM_LO << 30, l | PM_HI << 30]);
        } else if !self.g.is_unit(t) {
            self.b.params.push(l | PM_LO << 30);
        }
    }
    /// Reads the parameters of the fn at the cursor, and gives them their names.
    #[inline(always)]
    fn bind_params(&mut self, fun: &Func, ptys: &[Ty], pls: &[V]) {
        let g = self.g;
        for i in 0..fun.params.len() {
            while self.t() == k::HASH {
                self.param_attrs(u32::MAX);
            }
            let ty = ptys[i as usize];
            let v = pls[i as usize];
            if i == 0 && fun.has_self {
                while self.t() != kw(s::SELF) {
                    self.p += 1;
                }
                let n = self.bsym(self.p, s::SELF);
                self.bound_at = self.p;
                while self.t() != k::COMMA && self.t() != k::RP {
                    self.p = match self.t().kind() {
                        k::LT | k::SHL => g.skip_angles(self.p),
                        k::LP | k::LB | k::NTO => self.p + self.t().payload() + 1,
                        _ => self.p + 1,
                    };
                }
                self.push_var(n, ty, v);
                if self.dr {
                    self.declare(ty, v, true);
                }
                self.eat(k::COMMA);
                continue;
            }
            let q = if self.t() == kw(s::MUT) { self.p + 1 } else { self.p };
            if self.dr {
                self.declare(ty, v, true);
            }
            let nt = g.tok(q);
            let anon = g.tok(q + 1) != k::COLON && fun.of_trait().is_some() && self.unnamed();
            if anon {
            } else if nt.kind() == k::IDENT && g.tok(q + 1) == k::COLON && self.binds(nt.payload()) {
                if q == self.p {
                    self.bound_alone(q, nt.payload(), ty);
                }
                let n = self.bsym(q, nt.payload());
                self.bound_at = q;
                self.push_var(n, ty, v);
                self.p = q;
            } else {
                self.bind_base = self.undo.len();
                let q = self.p;
                let (b0, k0) = (self.pends(), self.pn.len());
                self.pat1(E::new(ty, v), 0, 0);
                self.irrefutable(ty, k0, q, exh::PARAM);
                self.matched(b0);
                if self.t() != k::COLON {
                    self.err("expected `:`");
                }
                self.p = q;
            }
            if !anon {
                self.skip_to(k::COLON);
            }
            while self.p < fun.sig + g.tok(fun.sig).payload() && self.t() != k::COMMA {
                if matches!(self.t().kind(), k::LP | k::LB) {
                    self.p += self.t().payload();
                }
                if self.at_lt(0) {
                    self.p = self.g.skip_angles(self.p);
                } else {
                    self.p += 1;
                }
            }
            self.p += 1;
        }
    }
    /// The library is made without checks for overflow, as that which comes with rustc, whatever the program is made
    /// with. Those of its fns and closures that have `#[rustc_inherit_overflow_checks]`, such as `pow` and `+` as a
    /// method, do as the program does. Is it missing before the item whose name is before `q`?
    #[cold]
    pub(crate) fn unmarked(&self, q: u32) -> bool {
        let Some(n) = self.g.syms.find("rustc_inherit_overflow_checks") else {
            return true;
        };
        let mut q = q - 1;
        loop {
            q -= 1;
            match self.g.tok(q).kind() {
                k::SEMI | k::LC | k::RC => return true,
                k::IDENT if self.g.tok(q).payload() == n => return false,
                _ => {}
            }
        }
    }
    pub(super) fn func1(&mut self, f: FnId) {
        self.reset();
        crate::lint::OfBody::again();
        if self.g.lines {
            self.first_line(f);
        }
        self.fast = crate::load::X0;
        let g = self.g;
        if g.lint.on || self.watching || g.fns[f].unsaf && g.lint.wants(crate::lint::l::unsafe_op_in_unsafe_fn) {
            self.begin_facts(f.into());
        }
        let fun = &g.fns[f];
        let (mut fret, mut me) = (fun.ret, fun.self_ty);
        (self.inbody, self.holes, self.uns) = (true, true, fun.unsaf && !fun.feat);
        if let Some(l) = &mut self.room.lnt {
            l.open = self.room.uns && self.g.lint.wants(crate::lint::l::unsafe_op_in_unsafe_fn);
            self.uns &= !l.open;
        }
        (self.gener, self.ghost) = (fun.np != 0, false);
        self.cur = Some(f);
        if f < g.base.fns || fun.konst && fun.np != 0 {
            self.drops_on();
        }
        self.openp = if self.wide { self.relaxed_of(f) } else { 0 };
        self.unsz = self.has_feat(Feature::UnsizedFnParams) && !fun.asyn;
        // TRIAL: worked out when the body was checked.
        let prepared = self.ahead.prepared(f);
        if fun.np != 0 && !fun.derived() && prepared.is_none() {
            self.module = fun.module;
            self.generics(fun.igt, fun.gt, fun.of_trait().is_some());
            if fun.anon {
                for i in self.psc.len() as u32..fun.np as u32 {
                    self.psc.push((opaque::NONAME, Ty::param(i), cgen::NO_CONST));
                }
            }
        }
        if (!fun.home.is_own() || fun.nb != 0) && prepared.is_none() {
            if fun.home.is_impl() {
                self.check_impl_fn(fun);
            }
            self.assume_fn(fun);
        }
        let mut ptys = g.list(fun.params);
        let mut nptys: Vec<Ty>;
        if let Some(before) = prepared {
            (self.psc, self.env, me, fret) = (before.psc, before.env, before.me, before.ret);
            (self.used, (self.own, self.owna), self.trown, self.saids) = (before.used, before.own, before.trown, before.saids);
        } else if fun.np != 0 {
            fret = self.nz(fret);
            if ptys.iter().any(|t| g.hasj(*t)) {
                nptys = ptys.iter().map(|t| self.nz(*t)).collect();
                ptys = &nptys;
            }
            if fun.self_ty != Ty::NONE && (!self.defs.is_empty() || g.hasj(fun.self_ty)) {
                me = self.nz(fun.self_ty);
                self.self_ty = me;
            }
        } else if fun.opaques.is_some() {
            fret = self.nz(fret);
        }
        (self.inner, self.kctx) = (
            fun.inner,
            fun.konst
                && !(self.g.feat(Feature::RustcAttrs)
                    && crate::collect::fn_attr(self.g, f, "rustc_do_not_const_check").is_some()),
        );
        (self.p, self.module, self.self_ty, self.ret) = (fun.sig + 1, fun.module, me, fret);
        if fun.opaques.is_some() {
            self.ret = self.hide(f);
            if !self.defs.is_empty() && ptys.iter().any(|t| g.hasj(*t)) {
                nptys = ptys.iter().map(|t| self.nz(*t)).collect();
                ptys = &nptys;
            }
        }
        self.b.ret = fret;
        (self.b.cabi, self.b.win) = (fun.cabi, fun.win);
        self.b.track = fun.track;
        let core = g.in_lib(fun.module);
        self.ub = g.ub && !core;
        if core {
            use crate::pre::*;
            self.b.lib = g.libopt as u8 * OPT | if self.unmarked(fun.sig) { NOCHK } else { DEPENDS };
        } else if fun.module < g.root.peek() {
            self.b.lib = self.checks(fun);
        } else if g.only_lib && crate::project::mixed_checks() {
            self.b.lib = self.checks_for_others(fun);
        }
        if fun.track && self.g.loud && !self.g.rt {
            self.b.def = self.g.srcpos(self.g.fn_start(fun));
        }
        self.unw = self.bdr && (g.unwind || g.unwinds && g.in_lib(fun.module));
        if g.unwinds && fun.cabi && !fun.derived() {
            self.b.stop = if f.bits() == g.lang[La::UNWDROP as usize].peek() {
                crate::unwind::kind::DROP
            } else if !g.lets_out(fun)
                && (!g.in_core(fun.module) || fun.module == g.fns[FnId::at(g.lang[La::UNWPERS as usize].peek())].module)
            {
                crate::unwind::kind::ABORT
            } else {
                0
            };
        }
        // It is read if it says what an opaque type is.
        if fun.nb != 0 && fun.opaques.is_none() && !fun.derived() && !self.trial && self.vain(fun) {
            if g.own(fun.sig) {
                self.misfit(f);
            }
            self.b.ret = t::UNIT;
            self.p = fun.body();
            self.raw(op::TRAP, Mode::NONE, t::UNIT, 0, 0);
            self.dead = true;
            return self.finish();
        }
        if fun.cabi && !fun.win && !fun.derived() {
            self.c_vectors(ptys, fret, fun.sig - 1, false);
        }
        if slice::wanted(self, f) {
            if self.ahead.now {
                return self.s_check(f, ptys);
            }
            let mut at = if *slice::SUM { slice::ticks() } else { 0 };
            match self.s_slice(f, ptys) {
                Ok(()) => return slice::done(self, f),
                Err(what) => {
                    slice::missing(self, f, what);
                    slice::undo(self);
                    slice::lap(&mut at, 5);
                    slice::OFF.set(true);
                    self.func1(f);
                    slice::OFF.set(false);
                    slice::lap(&mut at, 6);
                    if *slice::SUM {
                        slice::part(8, 1);
                    }
                    return;
                }
            }
        }
        let pls = self.params(ptys, fret, fun.cabi);
        let cost = slice::COST.with(|c| *c) && slice::AT.get()[3] != u64::MAX;
        if cost {
            slice::AT.set([slice::ticks(); 4]);
        }
        if self.thunk {
            return self.pass_on(f, ptys, pls);
        }
        if fun.derived() {
            let l: Vec<Ty> = ptys.to_vec();
            match fun.code.get() {
                FnCode::Constructor(x) => self.ctor_body(x, fret, &l, &pls),
                FnCode::Start(_) => {
                    let l: Vec<E> = l.iter().zip(&pls).map(|(t, v)| E::new(*t, *v)).collect();
                    if g.testing.peek() {
                        self.tests(&l);
                    } else if g.procmac.peek() {
                        self.macros(&l);
                    } else {
                        self.start(&l);
                    }
                }
                FnCode::NoAlloc => self.ret_(Self::unit()),
                FnCode::Alloc(which) => self.galloc_body(which, &l, &pls),
                _ => self.derived(f, &l, &pls),
            }
            self.pls = pls;
            return self.finish();
        }
        if fun.asyn {
            let v0 = self.vars.len();
            for (ty, v) in ptys.iter().zip(&pls) {
                if self.dr {
                    self.declare(*ty, *v, true);
                }
                self.vars.push(E::new(*ty, *v));
            }
            let kind = g.flow_of(fun);
            let (out, d) = (if kind == CloKind::Async { self.aout } else { t::UNIT }, self.rdst);
            let e = self.coroutine(
                Flow { kind, yt: self.aout, rt: Ty::NONE },
                fun.sig,
                true,
                out,
                d,
                None,
                |s| {
                    s.coro.tk = fun.body();
                    (0..ptys.len()).map(|i| s.argument((v0 + i) as u32)).collect::<Vec<V>>()
                },
                |s, pls| {
                    let u = s.undo.len();
                    s.bind_params(fun, ptys, &pls);
                    if (u..s.undo.len()).any(|i| s.undo[u..i].iter().any(|x| x.0 == s.undo[i].0)) {
                        s.err("two parameters have the same name");
                    }
                    s.p = fun.body();
                },
            );
            self.pls = pls;
            self.ret_(e);
            return self.finish();
        }
        self.bind_params(fun, ptys, &pls);
        if fun.vari {
            self.rest_param();
        }
        self.pls = pls;
        if self.undo.iter().any(|x| x.1 != 0) {
            self.err("two parameters have the same name");
        }
        self.p = fun.body();
        let byval = !fun.home.is_own() && fun.of_trait().is_some_and(|t| !fun.sized && !g.self_sized(t));
        let rt = self.ret;
        let d = self.rdst;
        let e = self.block(if rt == t::NEVER { Ty::NONE } else { rt }, d);
        self.p = self.tail;
        if !self.dead {
            if self.sh(e.ty()) == t::UNIT && rt != t::UNIT {
                self.must(rt, e.ty());
            }
            self.ret_(e);
        } else if e.ty() != rt {
            self.coerce(e, rt);
        }
        if cost {
            let a = slice::AT.get();
            let t = slice::ticks();
            slice::AT.set([a[0], a[0], t, 0]);
        }
        self.finish();
        if cost {
            slice::cost(self, f, "old");
        }
        if *slice::OLD {
            if *slice::DUMP && f >= self.g.base.fns {
                slice::dump(self);
            }
            slice::say(self, f, "old");
        }
        if !self.others.is_empty() {
            self.others.remove(0).raise();
        }
        if byval && !self.unsz {
            self.check_unsized(fun.body());
        } else if self.gener && !self.wide && fun.np != 0 && !g.in_core(self.module) {
            self.check_values(fun.body());
        }
        if self.kctx {
            self.const_drops(fun.body());
        }
        if self.g.growing.peek() && !self.of_lib() {
            self.endless_drops(fun.body());
        }
    }
    /// May what the `let` at `at` declares, an array of very many elements, be as big as it is?
    #[cold]
    pub(super) fn too_big(&mut self, at: u32) {
        self.huge = false;
        let Some(ty) = self.vars.last().map(|v| self.norm(v.ty(), true)) else {
            return;
        };
        if self.conc(ty) {
            crate::glob::moved(0, || at + 1, || self.g.layout(ty));
        }
    }
    /// Has `t` nothing to drop but what is bounded by `Destruct`? Whether that is `[const]` is not looked at.
    fn const_drop(&self, t: Ty) -> bool {
        if !self.nd(t) {
            return true;
        }
        let d = self.g.lang[La::DESTRUCT as usize].peek();
        if self.is_param(t) {
            return d != 0 && self.env.iter().any(|b| b.tr == TraitId::at(d) && self.sh(b.args) == t);
        }
        if let (0, false, Tk::Array(of, _)) = (mods(t), t.is_local(), self.g.kind(t)) {
            return self.const_drop(of);
        }
        mods(t) == 0
            && !t.is_local()
            && !matches!(self.g.itself(t), Some(Tk::Proj(..) | Tk::Dyn(..) | Tk::Tuple(..)))
            && self.adt_of(t).is_none_or(|a| {
                let a = &self.g.adts[a];
                a.drop.get().is_none_or(|im| {
                    self.g.timpls[im].konst && (!self.g.in_lib(a.module) || self.g.writes("const_destruct"))
                })
            })
            && self.g.drop_fields(t).iter().all(|x| self.const_drop(x.2))
    }
    /// Has every value of type `t` something to drop that is no `const`? One of an enum may have none.
    #[cold]
    pub(super) fn sure_drop(&self, t: Ty) -> bool {
        if mods(t) != 0 || t.is_local() || self.const_drop(t) {
            return false;
        }
        if self.is_param(t) {
            return true;
        }
        let g = self.g;
        if let Some(Tk::Array(of, n)) = g.itself(t) {
            return !n.is_zero() && self.sure_drop(of);
        }
        if let Some(a) = self.adt_of(t) {
            let a = &g.adts[a];
            if a.drop
                .get()
                .is_some_and(|im| !g.timpls[im].konst || g.in_lib(a.module) && !g.writes("const_destruct"))
            {
                return true;
            }
            if a.is_enum() {
                return false;
            }
        }
        matches!(g.itself(t), Some(Tk::App(..) | Tk::Struct(_) | Tk::Tuple(..) | Tk::Closure(..)))
            && g.drop_fields(t).iter().any(|x| self.sure_drop(x.2))
    }
    /// Rejects a constant or `const fn` that drops a parameter, or only what is left of it, as rustc knows of no parts,
    /// what surely needs it, or what a `&mut` may have changed. Other values may turn out to need none, which shows
    /// when it runs.
    pub(crate) fn const_drops(&mut self, tk: u32) {
        if self.b.ndrops != 0 && !self.of_lib() {
            self.const_drops1(tk);
        }
    }
    #[cold]
    fn const_drops1(&mut self, tk: u32) {
        let knows_parts = self.g.writes("const_precise_live_drops");
        let lent: Vec<usize> = self
            .lents
            .iter()
            .filter_map(|p| {
                let mut p = *p;
                while rk(p) == TMP {
                    let i = self.b.insts.get(ri(p))?;
                    if !matches!(i.op(), op::FIELD | op::PADD | op::ELEM) {
                        return None;
                    }
                    p = i.a;
                }
                matches!(rk(p), LOC | ADDR).then_some(ri(p))
            })
            .collect();
        let mut wrong = vec![];
        for i in &self.b.insts {
            if i.op() == op::DROP
                && !i.is_of_callee()
                && !(knows_parts && matches!(i.left(), Left::Parts(_)))
                && (matches!(rk(i.a), LOC | ADDR)
                    && (self.b.params.iter().any(|p| (p & 0x3fff_ffff) as usize == ri(i.a)) || lent.contains(&ri(i.a)))
                    // Moved in parts, so there were some.
                    || matches!(i.left(), Left::Parts(_))
                    || self.sure_drop(self.norm(i.ty, true)))
                && !self.const_drop(self.norm(i.ty, true))
            {
                let of_temp = self.temps.iter().rev().find(|temp| ri(i.a) == temp.0 as usize);
                let tk = of_temp.map_or(tk, |temp| temp.1);
                wrong.push((self.named_at(i.a, tk), self.tn(i.ty)));
            }
        }
        wrong.sort();
        wrong.dedup();
        let mut errors = wrong.into_iter().map(|(at, of)| {
            CompileError::new(at, format!("destructor of `{of}` cannot be evaluated at compile-time")).with_code(493)
        });
        if let Some(first) = errors.next() {
            self.others = errors.collect();
            first.raise();
        }
    }
    /// Rejects a provided body that has a value of type `Self`, or passes `Self` as a type argument, though it may not
    /// be `Sized`.
    #[inline(never)]
    pub(super) fn check_unsized(&self, tk: u32) {
        let g = self.g;
        let holds = |t: Ty| {
            let t = self.norm(t, true);
            g.holds_self(t, true)
        };
        // `Self` itself may go where the callee takes it.
        let calls = self.b.gcalls.iter().any(|&(f, a, n)| {
            let f = f.expect_fn();
            let own = (g.fns[f].of_trait().is_some() && !g.fns[f].sized) as u32;
            (own..n).any(|i| {
                let t = self.b.gargs[(a + i) as usize];
                holds(t) && !(self.norm(t, true) == t::PARAM0 && i < 64 && self.relaxed_of(f) >> i & 1 != 0)
            })
        });
        if calls || self.b.locals.iter().any(|l| holds(l.ty)) {
            fail(tk, "the size for values of type `Self` cannot be known at compilation time");
        }
    }
    /// Rejects a body that has a value whose type is a parameter that may have no size.
    #[inline(never)]
    fn check_values(&mut self, tk: u32) {
        // Each variable is told where it is named.
        let named: Vec<NamedValue> = self.named_values.drain(..).collect();
        for NamedValue { tok, ty } in named {
            let ty = self.norm(ty, true);
            let told = if mods(ty) == 0 {
                guard(|| self.check_value(ty, tok)).err()
            } else {
                None
            };
            self.others.extend(told);
        }
        if !self.others.is_empty() {
            self.others.remove(0).raise();
        }
        for i in 0..self.b.locals.len() {
            if self.unsz && self.b.params.iter().any(|p| (p & 0x3fff_ffff) as usize == i) {
                continue;
            }
            let mut t = self.b.locals[i].ty;
            if t < t::PARAM0 || t == Ty::NONE || mods(t) != 0 {
                continue;
            }
            if t.is_local() {
                t = self.norm(t, true);
            }
            self.check_value(t, tk);
        }
    }
    /// The same for the type `t` of a value.
    pub(super) fn check_value(&mut self, t: Ty, tk: u32) {
        let e = self.open_end(t);
        let i = e.param_number();
        if (i < 64 && self.relaxed_of(self.cur.unwrap().into()) >> i & 1 != 0 || mods(e) == 0 && self.g.open_proj(e))
            && !self.env_asks_size(e)
        {
            self.no_size(t, tk);
        }
    }
    /// The parameter or associated type that `t` ends in, if it depends on that whether it has a size; else some other
    /// type. An impl may say what the associated type is: `<Owned<N> as Storage>::Buffer`.
    pub(super) fn open_end(&mut self, mut t: Ty) -> Ty {
        loop {
            while mods(t) == 0 && !t.is_local() && !t.is_prim() && self.g.tail(t) == OPEN_TAIL {
                t = self.g.tail_type(t);
            }
            if !self.g.open_proj(t) {
                return t;
            }
            let told = self.nz(t);
            if told == t {
                return t;
            }
            t = told;
        }
    }
    /// Constant initialiser: returns the value if it folded, else leaves the value for `store_init`.
    pub fn const_init(&mut self, ty: Ty) -> Option<i64> {
        self.const_expr(ty, false, false).1
    }
    /// The same for an operand.
    pub fn const_one(&mut self, ty: Ty) -> Option<i64> {
        let (t, v) = self.const_expr(ty, true, false);
        self.unify(t, ty);
        v
    }
    /// Reads an expression into local 0, or if `one` an operand, for which `ty` is but a hint, or just a `block`.
    /// Returns its type, and the value if that is a known number.
    pub(super) fn const_expr(&mut self, ty: Ty, one: bool, block: bool) -> (Ty, Option<i64>) {
        (self.d.ext, self.d.lim) = (self.dr, 0);
        self.holes = true;
        self.newlocal(ty, MEM);
        let d = Dst { p: mk(ADDR, 0), off: 0 };
        let e = if block {
            self.primary(ty, d)
        } else if !one || std::mem::take(&mut self.whole) {
            self.expr(ty, d)
        } else if self.dr {
            self.unary::<true>(ty, d)
        } else {
            self.unary::<false>(ty, d)
        };
        let e = if one {
            let e = self.behind(e);
            let e = if !self.prom && ty != Ty::NONE && !ty.is_local() && mods(ty) != 0 {
                self.coerce(e, ty)
            } else {
                e
            };
            self.b.locals[0].ty = e.ty();
            e
        } else {
            self.coerce(e, ty)
        };
        // What is borrowed is the place: its value is no move out of it.
        self.within = match e.v() {
            L(p, o) | M(p, o) if one && rk(p) == OBJ && self.g.ob(ri(p)).cst => Some((p, o)),
            _ => None,
        };
        let e = if self.prom && !self.nd(e.ty()) {
            self.pre0::<false>(e)
        } else {
            e
        };
        let e = self.rv(e);
        self.leave(0);
        self.cinit = e.v();
        (e.ty(), if let S(r) = e.v() { self.b.cval(r) } else { None })
    }
    pub fn store_init(&mut self, ty: Ty) {
        let v = self.cinit;
        self.put(Dst { p: mk(ADDR, 0), off: 0 }, E::new(ty, v));
    }
}
