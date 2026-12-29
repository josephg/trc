//! Paths to items, their generic arguments, and constants and statics as values.
use super::*;

impl<'g> Fx<'g> {
    /// `<` type arguments `>` with the cursor at `<`.
    pub(super) fn targ_list(&mut self) -> Vec<Ty> {
        let of = std::mem::take(&mut self.argof);
        let (at, nb) = (self.p, self.binds.len());
        self.open_lt();
        let mut l = vec![];
        while !matches!(self.t(), k::GT | k::SHR | k::GE | k::SHREQ) {
            if self.t().kind() == k::LIFE {
                if !l.is_empty() {
                    self.err("type provided when a lifetime was expected");
                }
                self.life();
                if self.marking {
                    let n = self.g.tok(self.p - 1).payload();
                    self.slot(n);
                }
            } else if self.t().kind() == k::IDENT
                && (matches!(self.peek(1), k::EQ | k::COLON) || self.gat_bind().is_some())
            {
                let n = self.ident();
                self.eat(k::PATH);
                let node = self.trees.on.then(|| self.trees.begin());
                let own = if self.at_lt(0) { self.bind_args() } else { t::UNIT };
                self.p += 1;
                self.used = true;
                if self.g.tok(self.p - 1) == k::COLON {
                    if let Some(node) = node {
                        self.trees.is(said::Of::Bind(n));
                        self.trees.end(node);
                    }
                    self.room.binds.push((n, Ty::NONE, own, self.room.p));
                    self.skip_bounds();
                    if !self.eat(k::COMMA) {
                        break;
                    }
                    continue;
                }
                let im = self.impls;
                self.impls &= 3 | opaque::ALI;
                let t = self.ty_unsized();
                self.impls = im | self.impls & opaque::MET;
                if let Some(node) = node {
                    self.trees.is(said::Of::Bind(n));
                    self.trees.end(node);
                }
                self.binds.push((n, t, own, 0));
            } else if self.binds.len() != nb {
                self.err("generic arguments must come before the first constraint")
            } else if self.at_carg() {
                let saying = self.trees.hush();
                let t = self.carg(of, l.len());
                self.trees.go_on(saying);
                self.trees.constant();
                l.push(t);
            } else {
                (self.argat, self.argin) = (self.p, (of, l.len()));
                let t = self.ty_unsized();
                l.push(t);
            }
            if !self.eat(k::COMMA) {
                break;
            }
        }
        self.close_gt();
        // Not that of a list within this one, which may end with it.
        self.ltat = 0;
        if self.g.tok(at + 1).kind() == k::LIFE && self.inbody {
            self.ltat = at;
            crate::life::of_type(self.g, of, at);
        }
        l
    }
    /// Fails if parameter `t` of this fn, which may have no size, is argument `i` of fn `f`, which needs one. `own`:
    /// the parameters of this fn like that, once known.
    #[inline(never)]
    pub(super) fn passes(&self, t: Ty, f: FnId, i: u32, own: &mut Option<u64>) {
        // Provided methods: see `check_unsized`.
        let own = *own.get_or_insert_with(|| {
            if self.cur.is_none() {
                0
            } else {
                self.relaxed_of(self.cur.unwrap().into()) & !(self.g.fns[self.cur.unwrap()].of_trait().is_some() as u64)
            }
        });
        if t.param_number() < 64 && own >> t.param_number() & 1 == 0 || i < 64 && self.relaxed_of(f) >> i & 1 != 0 {
            return;
        }
        if self.env_asks_size(t) {
            return;
        }
        let close = self.p.saturating_sub(1);
        self.no_size(t, sizes::argument_with(self.g, f, i, close).unwrap_or(close));
    }
    /// Rejects `r` as argument `i` of fn `f` if that needs a size and `r` has none.
    #[inline]
    pub(super) fn sized_arg(&self, f: FnId, i: u32, r: Ty, own: &mut Option<u64>) {
        if r.param_number() < 64 || self.g.open_proj(r) {
            self.passes(r, f, i, own);
        }
        if self.g.lacking(r)
            && (i > 63
                || self.relaxed_of(f) >> i & 1 == 0
                || !self.g.no_size(r) && f >= NBF.into() && !self.g.any_pointee(&self.g.fns[f]))
        {
            let close = self.p.saturating_sub(1);
            let at = sizes::argument_with(self.g, f, i, close);
            self.no_size(
                r,
                at.unwrap_or_else(|| crate::spans::argument(self.g, close, Some(self.lang_tr(La::TSIZED).into()))),
            );
        }
    }
    /// Which parameters of fn `f` may stand for types without a size?
    #[cold]
    #[inline(never)]
    pub fn relaxed_of(&self, f: FnId) -> u64 {
        let g = self.g;
        if f < NBF {
            return u64::MAX;
        }
        let fun = &g.fns[f];
        if fun.derived() {
            return if fun.home.is_impl() {
                g.timpls[fun.home.expect_impl()].rlx
            } else if let (true, Some(a)) = (fun.home.is_own(), self.adt_of(fun.self_ty)) {
                // A tuple struct or variant as a fn.
                // What a field ends in has to be a value.
                let tail = g.adts[a].tail.param_number();
                (0..fun.np.min(64) as u32).fold(0, |r, i| r | ((self.relaxed(a, i) && i != tail) as u64) << i)
            } else {
                0
            };
        }
        // These two may not be known yet when it is asked for the first time. The rest is in the text.
        let known = match fun.of_trait() {
            Some(t) => (!fun.sized && !g.self_sized(t)) as u64,
            None if fun.home.is_impl() => g.timpls[fun.home.expect_impl()].rlx,
            None => 0,
        };
        let mut kept = self.rlx_read.take();
        if kept.is_empty() {
            kept.resize(256, (FCLONE, 0, 0));
        }
        let k = &mut kept[f.row() % 256];
        if k.0 != f {
            let (r, szd) = self.relaxed_read(fun);
            *k = (f, r, szd);
        }
        let r = (known | k.1) & !k.2;
        self.rlx_read.set(kept);
        r
    }
    /// What the text of fn `fun` says, see `G::relaxed_read`. Each argument of a call may ask, hence `rlx_read`.
    pub(super) fn relaxed_read(&self, fun: &Func) -> (u64, u64) {
        self.g.relaxed_read(fun)
    }
    pub(super) fn relaxed_in(&self, l: &[u32], at: &[(u32, u32)], r: &mut u64, szd: &mut u64) {
        self.g.relaxed_in(l, at, r, szd)
    }
    /// The arguments of a trait in the head of an impl must have a size, unless the trait says otherwise.
    pub(super) fn sized_head(&self, im: &TImpl) {
        let g = self.g;
        let args = g.trargs(im.tr, &im.args);
        let Some(i) = args.iter().position(|t| g.lacking(*t)) else {
            return;
        };
        let t = &g.traits[im.tr];
        if t.gt | t.tok == 0 {
            return;
        }
        let (mut r, mut szd, mut l) = (0, 0, vec![s::SELFTY]);
        if t.gt != 0 {
            g.generics(t.gt, |n, _| l.push(n));
        }
        self.relaxed_in(&l, &[(t.gt & !GC, 0), (t.tok, u32::MAX)], &mut r, &mut szd);
        let own = g.bounds.slice(im.b0, im.nb as usize);
        for i in i..args.len() {
            if g.lacking(args[i])
                && !own.iter().any(|b| b.tr == self.lang_tr(La::TSIZED) && b.args == args[i])
                && if i == 0 {
                    g.self_sized(im.tr)
                } else {
                    i > 63 || r & !szd & 1 << i == 0
                }
            {
                self.no_size(args[i], im.tok);
            }
        }
    }
    pub fn relaxed(&self, a: AdtId, i: u32) -> bool {
        relaxed(self.g, a, i)
    }
    /// Applies nominal type `ty` (a definition) to arguments.
    pub(super) fn apply(&mut self, tk: u32, ty: Ty, l: &[Ty]) -> Ty {
        let np = if mods(ty) == 0 {
            match self.g.tys[ty] {
                Tk::Struct(a) | Tk::Enum(a) => {
                    let a = &self.g.adts[a];
                    if a.lt != 0 {
                        self.lf |= 1;
                    }
                    a.np
                }
                _ => 0,
            }
        } else {
            0
        };
        let full;
        let l = if l.len() < np as usize {
            let a = self.g.adts[self.adt_of(ty).unwrap()];
            let mut v = l.to_vec();
            self.defaults(a.gt, a.module, None, &mut v);
            full = v;
            &full
        } else {
            l
        };
        if np as usize != l.len() {
            let Some(a) = self.adt_of(ty) else {
                fail(tk + 2, format!("type arguments are not allowed on builtin type `{}`", self.g.tyname(ty)));
            };
            let a = &self.g.adts[a];
            let (kind, name) = (crate::wording::adt_kind(a), self.g.name(a.name));
            let takes = crate::wording::takes(self.g, a.gt);
            crate::wording::wrong_count(tk, kind, name, "generic", takes, l.len() as u32).raise();
        }
        if np == 0 {
            if self.inbody && self.g.adtb.peek() {
                self.wf(ty, tk);
            }
            return ty;
        }
        let a = self.adt_of(ty).unwrap();
        for (i, &x) in l.iter().enumerate() {
            if x >= t::STR
                && self.lacking(x)
                && !self.relaxed(a, i as u32)
                && !self.granted(self.lang_tr(La::TSIZED), x)
            {
                self.no_size_here(x, tk);
            }
        }
        if self.inbody && self.cur.is_some() {
            self.open_args(a, l, tk);
        }
        let (gt, m) = {
            let a = &self.g.adts[a];
            (a.gt, a.module)
        };
        let mut fit;
        let l = if gt & GC != 0 || self.cargs {
            fit = l.to_vec();
            self.fit(gt, m, &mut fit, tk);
            &fit[..]
        } else {
            l
        };
        let r = if l.iter().all(|x| !x.is_local()) {
            self.intern_app(a, l)
        } else {
            let s = self.ltl.len() as u32;
            self.ltl.extend(l);
            self.newlt(Lt::App(a, Elems::own(s, np)))
        };
        if self.g.adtb.peek() {
            if self.inbody {
                self.wf_app(a, r, tk);
            } else if self.g.adts[a].nb != 0 {
                self.g.wfs.store(true, std::sync::atomic::Ordering::Relaxed);
            }
        }
        r
    }
    /// In a body: rejects parameters of the fn that may have no size as arguments `l` of the type `a`, if it needs one.
    #[inline]
    fn open_args(&mut self, a: AdtId, l: &[Ty], tk: u32) {
        for (i, &x) in l.iter().enumerate() {
            if x.param_number() >= 64 {
                continue;
            }
            if self.own_rlx.0 != self.cur {
                self.own_rlx = (self.cur, self.relaxed_of(self.cur.unwrap()));
            }
            if self.own_rlx.1 >> x.param_number() & 1 != 0 && !self.relaxed(a, i as u32) && !self.env_asks_size(x) {
                self.no_size(x, tk);
            }
        }
    }
    /// Adds the default values of the type parameters in the list at `gt` that `l` leaves out.
    #[cold]
    #[inline(never)]
    pub(crate) fn defaults(&mut self, gt: u32, module: ModId, me: Option<Ty>, l: &mut Vec<Ty>) {
        if me != Some(t::NEVER) {
            return self.defaults1(gt, module, me, l);
        }
        // It stands for the `Self` that a trait object hides, see `dyn_ty`.
        let (at, n) = (self.p - 1, l.len());
        let Err(e) = guard(|| self.defaults1(gt, module, me, l)) else {
            return;
        };
        if e.code().is_none_or(|code| code != "E0277") {
            std::panic::resume_unwind(Box::new(e));
        }
        let (mut i, mut name) = (0, s::SELFTY);
        self.g.generics(gt, |sym, _| {
            if i == n {
                name = sym;
            }
            i += 1;
        });
        fail(at, format!("the type parameter `{}` must be explicitly specified", self.g.name(name)))
    }
    fn defaults1(&mut self, gt: u32, module: ModId, me: Option<Ty>, l: &mut Vec<Ty>) {
        let g = self.g;
        let (all, gt) = (gt, gt & !GC);
        let (mut names, mut vals) = (vec![], vec![]);
        let end = g.skip_angles(gt);
        let (mut q, mut head, mut d) = (gt, true, 0);
        while q < end {
            let t = g.tok(q);
            match t.kind() {
                k::HASH if head => {
                    q = g.generic_attrs(q);
                    continue;
                }
                k::LT => d += 1,
                k::GT | k::GE => d -= 1,
                k::SHR | k::SHREQ => d -= 2,
                k::SHL => d += 2,
                k::LP | k::LB | k::LC => q += t.payload(),
                k::COMMA if d == 1 => {
                    head = true;
                    q += 1;
                    continue;
                }
                k::IDENT if head => {
                    names.push((t.payload(), g.tok(q - 1) == kw(s::CONST)));
                    vals.push(0);
                }
                _ => {}
            }
            match t {
                k::EQ | k::ADDEQ | k::GE | k::SHREQ if d == 1 => {
                    if let Some(v) = vals.last_mut() {
                        *v = q + 1;
                    }
                }
                _ => {}
            }
            if q + 1 < end && t != k::LT && t != kw(s::CONST) {
                head = false;
            }
            q += 1;
        }
        let psc: Vec<(u32, Ty, Ty)> = me
            .map(|m| (s::SELFTY, m, cgen::NO_CONST))
            .into_iter()
            .chain(names.iter().zip(l.iter()).map(|(n, t)| (n.0, *t, cgen::said_const(n.1))))
            .collect();
        let psc = std::mem::replace(&mut self.psc, psc);
        let saying = self.trees.hush();
        // The list that leaves them out may end in a `>>=`, and they have lists of their own.
        let save = (self.p, self.module, self.self_ty, self.half, self.halfo, self.eqp);
        (self.module, self.self_ty, self.half, self.halfo) = (module, Ty::NONE, false, false);
        let dfl = std::mem::replace(&mut self.dfl, (gt, 0));
        // An `impl Trait` is not allowed there, whoever leaves the argument out.
        let impls = self.impls;
        self.impls = 0;
        // The lifetimes in them are read by `record_defaults`, where `T` stands for itself.
        let marks = (std::mem::take(&mut self.marking), std::mem::take(&mut self.slo.rec));
        while l.len() < names.len() && vals[l.len()] != 0 {
            self.p = vals[l.len()];
            let (n, c) = names[l.len()];
            let i = l.len();
            let t = if c {
                self.carg_as(|f| {
                    f.cpars(all, module)
                        .get(i)
                        .copied()
                        .filter(|t| *t != cgen::NO_CONST)
                        .unwrap_or(Ty::NONE)
                })
            } else {
                self.ty_unsized()
            };
            self.psc.push((n, t, cgen::said_const(c)));
            l.push(t);
        }
        (self.marking, self.slo.rec) = marks;
        self.trees.go_on(saying);
        (self.dfl, self.impls) = (dfl, impls);
        (self.p, self.module, self.self_ty, self.half, self.halfo, self.eqp) = save;
        self.psc = psc;
    }
    /// Brings the parameters of up to two generic parameter lists into scope, in a trait after `Self`.
    pub fn generics(&mut self, igt: u32, gt: u32, tr: bool) -> (u32, u32) {
        self.psc.clear();
        if tr {
            self.psc.push((s::SELFTY, t::PARAM0, cgen::NO_CONST));
        }
        let g = self.g;
        let mut nig = 0;
        for (i, q) in [igt, gt].into_iter().enumerate() {
            if q != 0 {
                g.generics(q, |sym, at| {
                    let n = self.psc.len() as u32;
                    if n >= 64 {
                        if n >= t::NPARAM {
                            fail(at, "too many generic parameters");
                        }
                        t::one_more(n);
                    }
                    if self.psc.iter().any(|x| x.0 == sym) {
                        fail(
                            at,
                            format!(
                        "the name `{}` is already used for a generic parameter in this item's generic parameters",
                            g.name(sym)),
                        );
                    }
                    let c = if g.tok(at - 1) == kw(s::CONST) {
                        g.mark(sym, 1);
                        self.cpar_ty(at)
                    } else {
                        cgen::NO_CONST
                    };
                    self.psc.push((sym, Ty::param(n), c));
                });
            }
            if i == 0 {
                nig = self.psc.len() as u32;
            }
        }
        (nig, self.psc.len() as u32)
    }

    // ---- paths
    /// Reads the path at the cursor, which is in an expansion, with `f`: names in it may be those that a `macro` sees.
    #[cold]
    pub(super) fn at_site<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let old = (self.module, self.home);
        let m = self.home.unwrap_or(self.module);
        let s = self.g.near(self.p, m, self.t().payload());
        (self.module, self.home) = (s, (s != m).then_some(m));
        let r = f(self);
        (self.module, self.home) = old;
        r
    }
    /// Was `Self` all of the type at `q`, perhaps as a macro fragment?
    pub(super) fn just_self(&self, mut q: u32) -> bool {
        while self.g.tok(q).kind() == k::NTO {
            q += 1;
        }
        self.g.tok(q) == kw(s::SELFTY) && matches!(self.g.tok(q + 1).kind(), k::NTC | k::GT | k::GE | k::SHR | k::SHREQ)
    }
    /// Is the cursor at a `=`? It may be the end of a `>=`.
    #[inline]
    pub fn at_eq(&self) -> bool {
        self.t() == k::EQ || self.eqp == self.p
    }
    pub(super) fn close_gt(&mut self) {
        if self.eat(k::GT) {
            return;
        }
        if self.t() == k::SHR {
            self.half = !self.half;
            self.p += !self.half as u32;
            return;
        }
        self.close_eq();
    }
    /// Uses up a `>` of a `>=` or `>>=`; what comes after them is up to `at_eq`.
    #[cold]
    fn close_eq(&mut self) {
        let t = self.t();
        if t == k::SHREQ && !self.half {
            self.half = true;
            return;
        }
        if self.eqp != self.p && (t == k::GE || t == k::SHREQ) {
            self.half = false;
            self.eqp = self.p;
            return;
        }
        self.err(if t == k::PLUS {
            "expected a path on the left-hand side of `+`"
        } else {
            "expected `>`"
        })
    }
    /// `<.. as b>::sym`, a type.
    pub(super) fn item_ty(&mut self, b: Bound, sym: u32, tk: u32) -> Ty {
        let e = self.g.names.get(Owner::of_trait(b.tr.expect_trait()), sym).ty;
        if e.is_none() {
            fail(
                tk,
                format!(
                    "cannot find associated type `{}` in trait `{}`",
                    self.g.name(sym),
                    self.g.name(self.g.traits[b.tr.expect_trait()].name)
                ),
            );
        }
        let a = self.own_args(ATyId::of(e), b.args, tk);
        let saying = self.trees.hush();
        let r = self.proj(ATyId::of(e), a, tk);
        self.trees.go_on(saying);
        if saying.on {
            self.trees.is(said::Of::Item { it: ATyId::of(e), args: a });
        }
        self.slo.projected = Some((ATyId::of(e), a));
        // A bound may have been read on the way.
        self.nominal_ty = false;
        r
    }
    fn const_late(&mut self, c: ConstId, a: Ty, ty: Ty) -> E {
        // Pointers, also those to fns, are relocated: not known as a number.
        if self.cls(ty) == Cls::Scalar && mods(self.sh(ty)) == 0 && !matches!(self.lk(self.sh(ty)), Lt::FnPtr(_, _)) {
            return E::new(ty, S(self.raw(op::ACONST, Mode::NONE, ty, c.bits(), a.bits())));
        }
        let r = self.raw(op::ACADDR, Mode::NONE, t::USIZE, c.bits(), a.bits());
        self.roots.push((r, ty));
        self.const_use(E::new(ty, L(r, 0)), Holds::ANYTHING)
    }
    /// The const at the place `e`, in which there may be what `holds` says. One that `&` can change is copied at once,
    /// others when they are (`own`). One that is not known yet is copied by its type; if it turns out to hold neither,
    /// `PICK` takes the shared one. What needs drop waits for `addr_of`, since nobody may borrow it.
    pub(super) fn const_use(&mut self, e: E, holds: Holds) -> E {
        let t = self.sh(e.ty());
        if self.cmode || self.is_var(t) || self.cls(t) != Cls::Agg {
            return self.pre(e);
        }
        let (nd, cells) = (self.nd(t), t.is_local() || self.g.cells(t));
        if !nd && !cells {
            return self.pre(e);
        }
        if holds == Holds::NOTHING {
            return e;
        }
        let L(p, _) = e.v() else { return self.pre(e) };
        let late = rk(p) != OBJ;
        if late && nd || !cells || !holds.has(Holds::CELL) {
            return self.pre(e);
        }
        let L(q, _) = self.temp(e).v() else { unreachable!() };
        if late {
            E::new(e.ty(), L(self.e2(op::PICK, t::USIZE, p, q), 0))
        } else {
            E::new(e.ty(), M(q, 0))
        }
    }
    /// Const or static `c`, named by a closure in its own value: it is there before the closure is called.
    #[cold]
    fn const_own(&mut self, c: ConstId) -> E {
        let k = self.g.consts[c].clone();
        if k.kind.is_static() {
            return E::new(k.ty.peek(), L(mk(OBJ, k.obj.peek()), 0));
        }
        let none = self.g.intern_tuple(&[]);
        if self.cls(k.ty.peek()) == Cls::Scalar
            && mods(k.ty.peek()) == 0
            && !matches!(self.lk(k.ty.peek()), Lt::FnPtr(_, _))
        {
            return E::new(k.ty.peek(), S(self.raw(op::ACONST, Mode::NONE, k.ty.peek(), c.bits(), none.bits())));
        }
        let r = self.raw(op::ACADDR, Mode::NONE, t::USIZE, c.bits(), none.bits());
        self.roots.push((r, k.ty.peek()));
        self.const_use(E::new(k.ty.peek(), L(r, 0)), Holds::ANYTHING)
    }
    pub(super) fn const_place(&mut self, c: ConstId) -> E {
        let k = &self.g.consts[c];
        if k.unsaf {
            if !self.uns && !self.raw_static() {
                self.risky(
                    if k.kind == ConstKind::StaticMut {
                        "use of mutable static"
                    } else {
                        "use of extern static"
                    },
                    self.p - 1,
                );
            }
            if k.kind == ConstKind::StaticMut {
                self.of_static_mut();
            }
        }
        if self.g.consts[c].import.is_some() {
            return self.outer_static(c);
        }
        if self.g.consts[c].tls {
            return self.thread_place(c);
        }
        if self.incl && !self.cmode && crate::ceval::within(self.g, c) {
            return self.const_own(c);
        }
        // Of a static another constant needs no more than the address; the evaluator asks for the value when it reads
        // it. Nothing is read of a value without size, but it may be a cycle.
        if self.kclo && !self.g.consts[c].kind.is_static() {
            let t = crate::ceval::type_of(self.g, c);
            return self.const_late(c, self.g.intern(Tk::Tuple(List::EMPTY)), t);
        }
        if (self.cmode || self.kclo) && self.g.consts[c].kind.is_static() {
            crate::ceval::declare(self.g, c);
            if self.cls(self.g.consts[c].ty.peek()) == Cls::Unit {
                crate::ceval::need(self.g, c);
            }
        } else {
            crate::ceval::need(self.g, c);
        }
        let c = &self.g.consts[c];
        if let Some(v) = c.number().filter(|_| !c.kind.is_static()) {
            return E::new(c.ty.peek(), S(self.imm(v)));
        }
        let p = mk(OBJ, c.obj.peek());
        E::new(
            c.ty.peek(),
            if !c.kind.is_static() {
                let e = E::new(c.ty.peek(), L(p, 0));
                self.const_use(e, c.holds.peek()).v()
            } else {
                L(p, 0)
            },
        )
    }
    /// The copy that this thread has of static `c`. On wasm there is one thread.
    #[cold]
    fn thread_place(&mut self, c: ConstId) -> E {
        if self.cmode || self.kctx {
            self.err("thread-local statics cannot be accessed at compile-time");
        }
        crate::ceval::need(self.g, c);
        let k = &self.g.consts[c];
        let p = mk(OBJ, k.obj.peek());
        let y = self.g.layout(k.ty.peek());
        // One without size is the same for all.
        if self.g.target.arch == crate::target::Arch::Wasm32 || y.size == 0 {
            return E::new(k.ty.peek(), L(p, 0));
        }
        let p = self.raw(op::THREAD, Mode::NONE, t::USIZE, p, NOREF);
        E::new(k.ty.peek(), L(p, 0))
    }
    /// A static from an `extern` block: one of this program, or behind an address that the loader finds out.
    #[cold]
    fn outer_static(&mut self, c: ConstId) -> E {
        crate::ceval::need(self.g, c);
        let k = &self.g.consts[c];
        if let Some(own) = self.g.meant_static(c) {
            // What counts is how it is declared here.

            let u = std::mem::replace(&mut self.uns, true);
            let v = self.const_place(own).v();
            self.uns = u;
            if !self.cmode {
                return E::new(k.ty.peek(), v);
            }
        }
        // No constant can read it. `machine::publish` or the writers of files make an address in a constant that of the
        // static, not of its slot.
        if self.cmode {
            return E::new(k.ty.peek(), L(mk(OBJ, k.obj.peek()), 0));
        }
        if k.tls {
            self.err("unsupported: a `thread_local` static of another program");
        }
        // The slot itself is what has the address as its value.
        if k.val.peek() != 0 {
            return E::new(k.ty.peek(), L(mk(OBJ, k.obj.peek()), 0));
        }
        let p = self.load(t::USIZE, mk(OBJ, k.obj.peek()), 0);
        E::new(k.ty.peek(), L(p, 0))
    }
}
impl G {
    /// What the text of fn `fun` says of its parameters: which are `?Sized`, and which `Sized`.
    pub fn relaxed_read(&self, fun: &Func) -> (u64, u64) {
        let g = self;
        let (mut r, mut l) = (0, vec![]);
        if fun.of_trait().is_some() {
            l.push(s::SELFTY);
        }
        for q in [fun.igt, fun.gt] {
            if q != 0 {
                g.generics(q, |n, _| l.push(n));
            }
        }
        // The head of a trait impl has been read.
        let head = if fun.home.is_impl() { 0 } else { fun.igt & !GC };
        // Parameters that are `Sized` elsewhere, which outdoes `?Sized`.
        let mut szd = 0;
        // What follows the signature, up to the body.
        let wh = if fun.sig != 0 {
            fun.sig + g.tok(fun.sig).payload() + 1
        } else {
            0
        };
        // The `where` of an impl without a trait.
        let iw = if head == 0 {
            0
        } else {
            let mut q = g.skip_angles(head);
            loop {
                match g.tok(q).kind() {
                    k::LC => break 0,
                    k::LT | k::SHL => q = g.skip_angles(q),
                    k::LP | k::LB => q += g.tok(q).payload() + 1,
                    _ if g.tok(q) == kw(s::WHERE) => break q,
                    _ => q += 1,
                }
            }
        };
        let own = fun.of_trait().map_or(0, |t| g.traits[t].tok);
        // `Self` is a parameter as well in `impl<T: ?Sized> Tr for T`.
        let (n, me) = (l.len(), fun.self_ty.param_number());
        let alias = fun.of_trait().is_none() && (me as usize) < n && n < 64;
        if alias {
            l.push(s::SELFTY);
        }
        self.relaxed_in(
            &l,
            &[(head, 0), (iw, u32::MAX), (own, u32::MAX), (fun.gt & !GC, 0), (wh, u32::MAX)],
            &mut r,
            &mut szd,
        );
        if alias {
            szd = szd & !(1 << n) | (szd >> n & 1) << me;
        }
        if fun.anon {
            self.relaxed_impls(fun, n as u32, &mut r, &mut szd);
        }
        (r, szd)
    }
    /// What the bounds in `at` (from, to: 0 for the end of the list in `<>`, `u32::MAX` for a body) say of the
    /// parameters `l`: which are `?Sized`, which `Sized`.
    pub fn relaxed_in(&self, l: &[u32], at: &[(u32, u32)], r: &mut u64, szd: &mut u64) {
        let g = self;
        for (mut q, end) in at.iter().copied() {
            if q == 0 {
                continue;
            }
            let (q0, end) = (q, if end == 0 { g.skip_angles(q) } else { end });
            let mut on = None;
            while q < end {
                let t = g.tok(q);
                match t.kind() {
                    k::LC | k::SEMI | k::EOF if end == u32::MAX => break,
                    k::IDENT | k::KW if g.tok(q + 1) == k::COLON => on = l.iter().position(|n| *n == t.payload()),
                    k::COMMA => on = None,
                    k::LT | k::SHL if q > q0 => {
                        q = g.skip_angles(q);
                        continue;
                    }
                    k::LP | k::LB | k::LC => q += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(q) => {
                        if t == odd::QUEST {
                            q = unasked(g, q);
                        }
                        if let Some(i) = on {
                            if i < 64 {
                                *r |= 1 << i;
                            }
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => {
                        if let Some(i) = on {
                            if i < 64 {
                                *szd |= 1 << i;
                            }
                        }
                    }
                    _ => {}
                }
                q += 1;
            }
        }
    }
    /// Those that `impl A + ?Sized` in the parameters at `sig` stands for, which are numbered from `i` on.
    fn relaxed_impls(&self, fun: &Func, mut i: u32, r: &mut u64, szd: &mut u64) {
        let (g, sig) = (self, fun.sig);
        // In the order in which they became parameters.
        let gt = if fun.gt == 0 { sig } else { fun.gt & !GC };
        for q in (sig + 1..sig + g.tok(sig).payload()).chain(gt..sig) {
            if g.tok(q) != kw(s::IMPL) {
                continue;
            }
            if i > 63 {
                return;
            }
            let mut p = q + 1;
            loop {
                let t = g.tok(p);
                match t.kind() {
                    k::LT | k::SHL => {
                        p = g.skip_angles(p);
                        continue;
                    }
                    k::LP if g.tok(p + 1) != odd::QUEST => p += t.payload(),
                    k::ODD | k::IDENT if g.relaxing(p) => {
                        *r |= 1 << i;
                        if t == odd::QUEST {
                            p = unasked(g, p);
                        }
                    }
                    k::IDENT if t.payload() == s::SIZED => *szd |= 1 << i,
                    k::COMMA | k::GT | k::SHR | k::RP | k::RB | k::EQ | k::SEMI | k::EOF => break,
                    _ => {}
                }
                p += 1;
            }
            i += 1;
        }
    }
}
