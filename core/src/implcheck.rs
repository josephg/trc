//! Impls against the traits they are for, which impls overlap, and whether a type may be written as it is.
use super::*;

impl<'g> Fx<'g> {
    /// Requires what the definitions of the types in `t` require of their arguments.
    pub fn wf(&mut self, t: Ty, tk: u32) {
        let t = self.sh(t);
        let t = if mods(t) != 0 {
            let mut t = t;
            while mods(t) != 0 {
                t = self.deref_ty(t).1;
            }
            t
        } else {
            t
        };
        match self.lk(t) {
            Lt::App(a, s) => {
                self.wf_app(a, t, tk);
                for i in 0..s.len() {
                    let e = self.telem(s, i);
                    self.wf(e, tk);
                }
            }
            Lt::Tuple(s) => {
                for i in 0..s.len() {
                    let e = self.telem(s, i);
                    self.wf(e, tk);
                }
            }
            Lt::Array(e, _) | Lt::Slice(e) | Lt::FnPtr(e, _) => self.wf(e, tk),
            Lt::Dyn(_, e, _) => {
                self.wf(e, tk);
                if !t.is_local() {
                    self.wf_object(t, tk);
                }
            }
            _ => {
                if !t.is_local() && !t.is_prim() {
                    match self.g.tys[t] {
                        Tk::Proj(it, a) => {
                            let x = &self.g.atys[it];
                            if x.sized || x.nw != 0 {
                                self.own_where(it, a, tk);
                            }
                        }
                        Tk::Struct(a) | Tk::Enum(a) => self.wf_plain(a, tk),
                        _ => {}
                    }
                }
            }
        }
    }
    /// To an object type belongs also what the supertraits of its trait say of associated types. Where `T::V` is in
    /// that, `T` needs its trait: in `dyn Tr<T>` with `trait Tr<T: Has>: Fn(&T::V)`, which says what `Output` is. Of
    /// `trait Tr<T: Has>: Other<T::V>` rustc asks nothing.
    #[cold]
    #[inline(never)]
    pub(super) fn wf_object(&mut self, t: Ty, tk: u32) {
        let g = self.g;
        let mut traits = self.dyn_parts(t, t);
        traits.retain(|b| b.tr.is_trait() && g.supers_name(b.tr, 0));
        let mut i = 0;
        while let Some(&b) = traits.get(i) {
            i += 1;
            let x = &g.traits[b.tr.expect_trait()];
            for sup in g.bounds.slice(x.b0 as usize, x.ns as usize) {
                let args = crate::glob::guard(|| g.subst(sup.args, g.trargs(b.tr.expect_trait(), &b.args)));
                // For a known `T` this looks for the impl.
                let args = args.unwrap_or_else(|e| fail(tk, e.msg));
                if !sup.tr.is_trait() {
                    self.wf_items(args, tk);
                } else if g.supers_name(sup.tr, 0) && !traits.iter().any(|other| other.tr == sup.tr) {
                    traits.push(Bound { tr: sup.tr, args });
                }
            }
        }
    }
    #[inline(never)]
    pub(super) fn wf_app(&mut self, a: AdtId, t: Ty, tk: u32) {
        let x = &self.g.adts[a];
        if x.nb == 0 {
            return;
        }
        let gv = self.app_args(t);
        for b in self.g.bounds.slice(x.b0 as usize, x.nb as usize) {
            let a = self.inst(b.args, gv);
            self.oblige(b.tr, a, Written::at(tk));
        }
    }
    /// The same for struct or enum `a`, which has no parameters but maybe lifetimes: `where &'a u8: Tr`.
    #[inline]
    pub(super) fn wf_plain(&mut self, a: AdtId, tk: u32) {
        let x = &self.g.adts[a];
        for b in self.g.bounds.slice(x.b0 as usize, x.nb as usize) {
            self.oblige(b.tr, b.args, Written::at(tk));
        }
    }
    /// Requires what the traits in bounds require besides their supertraits, which the bounds imply, and that all their
    /// types are well-formed.
    pub fn wf_bounds(&mut self, b0: u32, nb: u32, tk: u32) {
        let mut at = b0;
        let Err(mut e) = crate::glob::guard(|| {
            for i in b0..b0 + nb {
                at = i;
                self.piece(|fx| fx.wf_bound(i, tk));
            }
        }) else {
            return;
        };
        if e.tok == tk {
            let before = self.g.bounds.slice(b0 as usize, (at - b0) as usize);
            e.tok = self.clause(before, &self.g.bounds[at as usize], tk).unwrap_or(tk);
        }
        std::panic::resume_unwind(Box::new(e))
    }
    /// Where `bound` is written in the head of the item with its name at `tk`, which has those of `before` first: found
    /// by the name of its trait.
    #[cold]
    pub(super) fn clause(&self, before: &[Bound], bound: &Bound, tk: u32) -> Option<u32> {
        let g = self.g;
        if !bound.tr.is_trait() {
            return None;
        }
        let name = tok(k::IDENT, g.traits[bound.tr.expect_trait()].name);
        let nth = before.iter().filter(|other| other.tr == bound.tr).count();
        let begins = |t: u32| {
            [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::TYPE]
                .iter()
                .any(|w| t == kw(*w))
        };
        let from = (tk.saturating_sub(1000)..tk).rev().find(|q| begins(g.tok(*q)))?;
        // Behind `:`, `+`, `impl`, `for<'a>` or `[const]`, and maybe a path.
        let bounds = |q: &u32| {
            let mut p = *q - 1;
            while g.tok(p) == k::PATH {
                p -= 2;
            }
            let is_behind = matches!(g.tok(p).kind(), k::COLON | k::PLUS | k::GT | k::RB | k::RP | k::LP);
            p > from && (is_behind || g.tok(p) == kw(s::IMPL))
        };
        (from..cond::end(g, tk)).filter(|q| g.tok(*q) == name && bounds(q)).nth(nth)
    }
    fn wf_bound(&mut self, i: u32, tk: u32) {
        let g = self.g;
        for b in g.bounds.slice(i as usize, 1) {
            // As in rustc, nothing is asked of those with `for<'a>`.
            if g.binders.lock().unwrap().iter().any(|x| x.0 == *b) {
                continue;
            }
            let a = self.nz(b.args);
            self.wf(a, tk);
            self.wf_items(a, tk);
            // `Item<u8> = X`: what the associated type asks of its own arguments.
            if let Some(it) = b.tr.as_item().filter(|it| g.atys[*it].asks_of_own()) {
                let of = self.pair(a).0;
                self.own_where(it, of, tk);
            }
            if !b.tr.is_trait() || a.is_local() {
                continue;
            }
            let t = &g.traits[b.tr.expect_trait()];
            let me = if t.ns != t.nb {
                self.identity(b.tr.expect_trait())
            } else {
                Ty::NONE
            };
            for r in g.bounds.slice((t.b0 + t.ns) as usize, (t.nb - t.ns) as usize) {
                // What a trait says of its own associated types is implied too.
                if let Tk::Proj(it, a) = g.kind(g.bself(r)) {
                    if g.atys[it].of.peek().is_trait(b.tr.expect_trait()) && self.own_split(it, a).0 == me {
                        continue;
                    }
                }
                let x = g.subst(r.args, g.trargs(b.tr.expect_trait(), &a));
                self.oblige(r.tr, x, Written::at(tk));
            }
        }
    }
    /// What is left of `<T as Tr>::Item` in the type `t` of a bound requires `T: Tr`.
    fn wf_items(&mut self, t: Ty, tk: u32) {
        let t = self.sh(t);
        if t.is_local() || !self.g.hasj(t) {
            return;
        }
        if mods(t) != 0 {
            let to = self.deref_ty(t).1;
            return self.wf_items(to, tk);
        }
        match self.lk(t) {
            Lt::App(_, s) | Lt::Tuple(s) => {
                for i in 0..s.len() {
                    let e = self.telem(s, i);
                    self.wf_items(e, tk);
                }
            }
            Lt::Array(e, _) | Lt::Slice(e) => self.wf_items(e, tk),
            _ => {
                if let Some(Tk::Proj(it, a)) = self.g.itself(t) {
                    if !self.g.opaque(it) {
                        let args = self.g.own_split(it, a).0;
                        self.oblige(self.g.trait_of(it).into(), args, Written::at(tk));
                    }
                }
            }
        }
    }
    /// Does fn `f` of a trait impl have the signature that the trait asks for?
    #[inline(never)]
    pub(super) fn check_impl_fn(&mut self, f: &Func) {
        let g = self.g;
        let im = g.timpls[f.home.expect_impl()];
        let tf = &g.fns[FnId::of(g.names.get(Owner::of_trait(im.tr), f.name).val)];
        let bad = |m: &str| {
            let kind = if f.has_self { "method" } else { "associated function" };
            fail(crate::spans::generics_of(g, f.sig), format!("{kind} `{}` {m}", g.name(f.name)))
        };
        let incompatible = |label: &str| {
            let first = format!("method `{}` has an incompatible type for trait", g.name(f.name));
            CompileError::new(f.sig - 1, first).label(label).raise()
        };
        if g.feat(crate::mac::UNBOXED) && !f.derived() && g.rust_call(tf) != g.rust_call(f) {
            incompatible("only one of them is `extern \"rust-call\"`");
        }
        if tf.np - tf.nig != f.np - f.nig {
            let count = |f: &Func| f.np - f.nig;
            let word = |n: u16| if n == 1 { "parameter" } else { "parameters" };
            bad(&format!(
                "has {} type {} but its trait declaration has {} type {}",
                count(f),
                word(count(f)),
                count(tf),
                word(count(tf))
            ));
        }
        if tf.anon != f.anon {
            bad(
                "has an incompatible signature for its trait: one of them has `impl Trait` where the other has a type \
                parameter",
            );
        }
        crate::life::same_early(g, tf, f);
        if (tf.gt | f.gt) & GC != 0 && self.cpars(tf.gt, tf.module) != self.cpars(f.gt, f.module) {
            let msg = format!(
                "{} `{}` has an incompatible generic parameter for trait `{}`",
                crate::wording::kind_of_fn(f),
                g.name(f.name),
                g.name(g.traits[im.tr].name)
            );
            CompileError::new(f.gt & !GC, msg).with_code(53).raise();
        }
        if f.feat && !tf.unsaf {
            fail(
                crate::attr::attr_of(g, f.sig - 1, "target_feature"),
                "cannot be applied to safe trait method: `#[target_feature(..)]`",
            );
        }
        if f.unsaf != tf.unsaf && !f.feat {
            incompatible("one of them is `unsafe`");
        }
        if tf.has_self != f.has_self {
            let with = if f.has_self { f } else { tf };
            let mut written = String::new();
            let mut end = with.sig + 1;
            while g.tok(end) != kw(s::SELF) {
                end += 1;
            }
            g.write_text(with.sig + 1, end + 1, &mut written);
            let (here, there) = if f.has_self {
                ("impl", "trait")
            } else {
                ("trait", "impl")
            };
            let msg = format!(
                "method `{}` has a `{}` declaration in the {here}, but not in the {there}",
                g.name(f.name),
                written.replace(' ', "").replace("mut", "mut ")
            );
            fail(crate::attr::head_of(g, f.sig - 1), msg);
        }
        if (tf.cabi || f.cabi) && (g.fn_marks(tf) ^ g.fn_marks(f)) & !6 != 0 {
            incompatible("they have different ABIs");
        }
        if g.feat(crate::mac::SPLAT) && !f.derived() && g.splat(tf, false) != g.splat(f, false) {
            incompatible("only one of them has `rustc_splat`");
        }
        if tf.params.len() != f.params.len() {
            fail(
                match f.params.len() {
                    0 => f.sig - 1,
                    _ if f.has_self => f.sig + 1,
                    _ => crate::spans::sig_type(g, f.sig, 0),
                },
                {
                    let (name, tr) = (g.name(f.name), g.name(g.traits[im.tr].name));
                    let (own, asked) = (f.params.len(), tf.params.len());
                    let plural = if own == 1 { "" } else { "s" };
                    format!(
                        "method `{name}` has {own} parameter{plural} but the declaration in trait `{tr}::{name}` has \
                        {asked}"
                    )
                },
            );
        }
        if g.hasj(tf.ret) {
            self.refines(&im, tf, f);
        }
        let mut l = g.trargs(im.tr, &im.args).to_vec();
        l.extend((f.nig..f.np).map(|i| Ty::param(i as u32)));
        let list = |f: &Func| g.list(f.params);
        // Types that match as they are, and no bounds of its own: nothing to prove.
        if f.nb as u32 == im.nb
            && list(tf)
                .iter()
                .chain([&tf.ret])
                .zip(list(f).iter().chain([&f.ret]))
                .all(|(a, b)| !g.hasj(*a) && g.subst(*a, &l) == *b)
        {
            return;
        }
        let mut sig = vec![];
        if f.nb == 0 || !self.vain(f) {
            for (a, b) in list(tf).iter().chain([&tf.ret]).zip(list(f).iter().chain([&f.ret])) {
                sig.push((g.subst(*a, &l), *b));
            }
        }
        // Its own bounds may ask no more than the trait's do.
        let mut env = g.bounds.slice(im.b0 as usize, im.nb as usize).to_vec();
        // Not those of the trait itself: that they hold is asked of the impl, and they would hide what an associated
        // type is there.
        let t = &g.traits[im.tr];
        env.extend(
            g.bounds.slice(tf.b0 as usize, tf.nb as usize)[(t.nb - t.na) as usize..]
                .iter()
                .map(|b| Bound { tr: b.tr, args: g.subst(b.args, &l) }),
        );
        self.assume_all(&env);
        for b in &g.bounds.slice(f.b0 as usize, f.nb as usize)[im.nb as usize..] {
            // `[T]: Sized` holds here if the trait says it, though it never does

            if !(self.env.contains(b)
                || g.hasj(b.args) && {
                    let args = self.nz(b.args);
                    self.env.contains(&Bound { tr: b.tr, args })
                }
                || tf.sized && b.tr == g.lang_tr(La::TSIZED) && b.args == l[0])
            {
                self.prove(b.tr, b.args, Written::at(f.sig));
            }
        }
        for (i, (a, b)) in sig.into_iter().enumerate() {
            let (a, b) = (self.nz(a), self.nz(b));
            if a != b && !g.but_marks(a, b) {
                let first = format!("method `{}` has an incompatible type for trait", g.name(f.name));
                CompileError::new(crate::spans::sig_type(g, f.sig, i as u32), first)
                    .label(g.mismatch_label(a, b))
                    .raise();
            }
        }
        self.cut_env(0);
        self.seenp.clear();
    }
    /// Proves a bound on associated type `it` for impl `im`. An error is where the impl gives the type.
    fn prove_item(&mut self, tr: Asks, args: Ty, im: &TImpl, it: ATyId) {
        let g = self.g;
        if tr.is_trait() && !args.is_local() && !g.hasp(args) && !g.hasj(args) && g.holds(tr, args, 0) {
            return;
        }
        let at = self.g.given_at(im, it);
        // Behind a `default` it could be any type; the one that is given counts too.
        if im.dfl && g.atys[it].np == 0 {
            let t = &g.traits[im.tr];
            let k = t.nf + t.nc + it.behind(t.t0);
            let v = g.iitems[(im.items + k) as usize];
            if v.is_some() && g.is_default(im, k) {
                let v = self.nz(v.ty());
                let on = |tr: TraitId, a: Ty| g.on_self(v, &g.trargs(tr, &a)[1..]);
                let args = if tr.is_trait() {
                    on(tr.expect_trait(), args)
                } else {
                    let (a, y) = g.pair(args);
                    g.intern_tuple(&[on(g.trait_of(tr.expect_item()), a), y])
                };
                // Within its bounds the associated type is that one.
                let args = g.swap(args, g.intern(Tk::Proj(it, im.args)), v);
                self.prove(tr, args, Written::at(at));
            }
        }
        // `T: Tr` is known by a trait below, so that `T::X` is not taken for what this impl gives. But that is meant.
        if self.env.contains(&Bound { tr: im.tr.into(), args: im.args }) {
            let t = &g.traits[im.tr];
            let own: Vec<Ty> = (0..g.atys[it].np).map(|i| Ty::param(im.np + i)).collect();
            let all = if own.is_empty() {
                im.args
            } else {
                g.intern_tuple(&[im.args, g.intern_tuple(&own)])
            };
            let v = g.iitems[(im.items + t.nf + t.nc + it.behind(t.t0)) as usize];
            if v.is_some() {
                let v = self.nz(v.ty());
                self.prove(tr, g.swap(args, g.intern(Tk::Proj(it, all)), v), Written::at(at));
                return;
            }
        }
        self.prove(tr, args, Written::at(at));
    }
    /// An impl must also satisfy its trait's supertraits and other bounds.
    pub fn check_impl(&mut self, id: TImplId, im: &TImpl) {
        self.given_item = None;
        let Err(mut e) = crate::guard(|| self.check_impl0(id, im)) else {
            return;
        };
        if let Some(it) = self.given_item.filter(|_| matches!(e.tok, x if x == im.tok || x == 0)) {
            e.tok = self.g.given_at(im, it);
        }
        std::panic::resume_unwind(Box::new(e));
    }
    fn check_impl0(&mut self, id: TImplId, im: &TImpl) {
        let g = self.g;
        let t = g.traits[im.tr];
        if im.neg {
            return;
        }
        if g.ready.peek() >= 3 {
            self.sized_head(im);
        }
        if !g.feat(crate::mac::SPECIAL) {
            for k in 0..t.nf + t.nc + t.nt {
                if g.iitems[(im.items + k) as usize].is_none()
                    && (k < t.nf && {
                        let f = &g.fns[t.f0.nth(k)];
                        !f.has_body() && f.sized
                    } || k >= t.nf + t.nc && g.atys[t.t0.nth(k - t.nf - t.nc)].sized)
                    && !g.skips(im, k)
                {
                    fail(
                        im.tok,
                        format!(
                            "not all trait items implemented, missing: `{}`",
                            g.name(if k < t.nf {
                                g.fns[t.f0.nth(k)].name
                            } else {
                                g.atys[t.t0.nth(k - t.nf - t.nc)].name
                            })
                        ),
                    );
                }
            }
        }
        if t.nb | t.nt == 0 {
            return;
        }
        self.reset();
        self.p = im.tok;
        self.inbody = true;
        self.head_rlx = im.rlx_said();
        self.assume_all(g.bounds.slice(im.b0 as usize, im.nb as usize));
        for (i, v) in g
            .iitems
            .slice((im.items + t.nf + t.nc) as usize, t.nt as usize)
            .iter()
            .enumerate()
        {
            if v.is_some() && g.atys[t.t0.nth(i as u32)].np == 0 {
                self.given_item = Some(t.t0.nth(i as u32));
                self.piece(|fx| {
                    fx.nz(v.ty());
                });
            }
        }
        self.given_item = None;
        for b in g.bounds.slice(t.b0 as usize, t.nb as usize) {
            let a = g.subst(b.args, g.trargs(im.tr, &im.args));
            // `trait Tr: Iterator<Item = Self::X>`: it is the `X` that is wrong.
            let is = if b.tr.as_item().is_some() {
                g.pair(b.args).1
            } else {
                Ty::NONE
            };
            self.given_item = match is {
                Ty::NONE => None,
                is if mods(is) != 0 => None,
                is => match g.tys[is] {
                    Tk::Proj(it, _) if g.atys[it].of.peek().is_trait(im.tr) => Some(it),
                    _ => None,
                },
            };
            let of = if b.tr.is_trait() && mods(g.bself(b)) == 0 {
                g.tys[g.bself(b)]
            } else {
                Tk::Prim
            };
            // With a type that the impl gives the error is there: see `check_impl`.
            let given = self.given_item.is_some();
            let place = || {
                if g.bself(b) == t::PARAM0 && !given {
                    crate::spans::self_type(g, im.tok)
                } else {
                    im.tok
                }
            };
            self.piece_at(im.tok, place, |fx| {
                match of {
                    Tk::Proj(it, _) if g.atys[it].of.peek().is_trait(im.tr) => {
                        fx.prove_item(b.tr, a, im, it);
                    }
                    _ => {
                        fx.prove(b.tr, a, Written::at(im.tok));
                    }
                }
                fx.demand_supers(b.tr, a, im.tok);
            });
        }
        self.given_item = None;
        if im.konst && g.feat(crate::mac::CONSTT) {
            self.cimpl(id, im);
        }
        // Is there a `where` at a type of this impl?
        let says = t.nt != 0 && g.wheres.lock().unwrap().iter().any(|w| w.0 == id);
        for it in t.t0.run(t.nt) {
            let x = g.atys[it].clone();
            self.given_item = Some(it);
            let (e, s) = (self.env.len(), self.seenp.len());
            if g.iitems[(im.items + t.nf + t.nc + it.behind(t.t0)) as usize].is_none()
                && g.skips(im, t.nf + t.nc + it.behind(t.t0))
            {
                continue;
            }
            if x.name == s::IMPL {
                let f = g
                    .fn_around(&t, &x)
                    .map_or(Def::NONE, |f| g.iitems[(im.items + f.behind(t.f0)) as usize].def());
                if f.is_some() {
                    let f = &g.fns[FnId::of(f)];
                    self.assume_all(g.bounds.slice(f.b0 as usize, f.nb as usize));
                }
            }
            let l = if x.np | x.nw != 0 || x.gt != 0 || x.sized || says {
                self.gat_impl(id, im, it)
            } else {
                g.trargs(im.tr, &im.args).to_vec()
            };
            for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
                let args = g.subst(b.args, &l);
                self.piece(|fx| {
                    fx.prove_item(b.tr, args, im, it);
                    fx.demand_supers(b.tr, args, im.tok);
                });
            }
            // None: the impl does not give it, or it is wrong there, which is told.
            let given = g.iitems[(im.items + t.nf + t.nc + it.behind(t.t0)) as usize];
            if x.np != 0 && given.is_some() {
                self.nz(given.ty());
            }
            self.cut_env(e);
            self.seenp.truncate(s);
        }
    }
    /// `args: tr` was proved: do the supertraits hold too? The impl that gives it was asked for them itself. They need
    /// a proof only if an impl of one leans on a trait below it: with `trait P: Copy`, `trait C: P` and `impl<T: C> P
    /// for T` the impls of `P` and `C` take `Copy` from each other, and nobody has it.
    #[inline]
    fn demand_supers(&mut self, tr: Asks, args: Ty, tk: u32) {
        // A trait without supertraits passes nothing on.
        if tr.is_trait() && self.g.traits[tr.expect_trait()].ns != 0 {
            let me = self.trself(tr.expect_trait(), args);
            if self.one_leans(tr, me, 0) {
                self.supers(tr, args, tk, 0);
            }
        }
    }
    /// `leans` of `tr` or a supertrait.
    fn one_leans(&mut self, tr: Asks, me: Ty, depth: u32) -> bool {
        let g = self.g;
        let t = &g.traits[tr.expect_trait()];
        let supers = g.bounds.slice(t.b0 as usize, t.ns as usize);
        depth < 16
            && t.ns != 0
            && (self.leans(tr.expect_trait(), me)
                || supers.iter().any(|b| b.tr.is_trait() && self.one_leans(b.tr, me, depth + 1)))
    }
    /// Is there an impl of trait `tr` for types like `me` with a bound on the same type by a trait that has `tr` as a
    /// supertrait? Or one for an associated type, whose trait may say the same: `impl<T: Has> P for T::It`.
    pub(super) fn leans(&mut self, tr: TraitId, me: Ty) -> bool {
        let g = self.g;
        let head = self.head(me);
        if let Some(known) = self.leaning.get(&(tr, head)) {
            return *known;
        }
        let mut leans = false;
        for h in [ANY, head] {
            let mut l = g.impls_for(tr, h, || None);
            while let Some((_, im)) = l.next(g) {
                let own = g.trargs(im.tr, &im.args)[0];
                leans |= g.hasj(own);
                leans |= g.bounds.slice(im.b0 as usize, im.nb as usize).iter().any(|b| {
                    b.tr.is_trait()
                        && g.traits[b.tr.expect_trait()].ns != 0
                        && g.bself(b) == own
                        && g.has_super(b.tr.expect_trait(), tr, 0)
                });
            }
        }
        self.leaning.insert((tr, head), leans);
        leans
    }
    #[cold]
    pub(super) fn supers(&mut self, tr: Asks, a: Ty, tk: u32, depth: u32) {
        let g = self.g;
        let t = &g.traits[tr.expect_trait()];
        for b in g.bounds.slice(t.b0 as usize, t.ns as usize) {
            let a = self.nz(g.subst(b.args, g.trargs(tr.expect_trait(), &a)));
            self.oblige(b.tr, a, Written::at(tk));
            if b.tr.is_trait() && depth < 16 {
                self.supers(b.tr, a, tk, depth + 1);
            }
        }
    }
    /// The scope of a type outside bodies that must be well-formed, see `wf`.
    pub fn enter_wf(&mut self, b0: u32, nb: u32, f: Option<&Func>, tk: u32) {
        self.reset();
        self.inbody = true;
        self.p = tk + 1;
        if let Some(f) = f {
            self.assume_fn(f);
        } else {
            self.assume_all(self.g.bounds.slice(b0 as usize, nb as usize));
        }
    }
    /// That of trait impl `im`.
    pub fn enter_wf_impl(&mut self, im: &TImpl) {
        self.enter_wf(im.b0, im.nb, None, im.tok);
        self.head_rlx = im.rlx_said();
    }
    /// That of struct or enum `i`.
    pub fn enter_wf_adt(&mut self, i: AdtId) {
        let a = &self.g.adts[i];
        self.enter_wf(a.b0, a.nb, None, a.tok - 1);
        self.head_rlx = (0..a.np.min(64)).fold(0, |r, k| r | u64::from(self.relaxed(i, k)) << k);
    }
    /// The header of trait impl `x` with its associated types replaced; one that nothing is known of leaves a variable.
    #[cold]
    pub fn head_as_bound(&mut self, x: &TImpl) -> Ty {
        let m = self.module;
        self.enter_wf(x.b0, x.nb, None, x.tok);
        (self.module, self.spec, self.fuel) = (m, true, FUEL);
        let t = self.nz(x.args);
        self.norm(t, false)
    }
    /// Fails unless `args: tr` follows from the bounds in scope.
    pub fn demand(&mut self, tr: Asks, args: Ty, tk: u32) {
        self.oblige(tr, args, Written::at(tk));
    }
    /// Item `sym` of a trait that `ty` implements, by a bound or a trait in scope.
    #[cold]
    pub(super) fn trait_item(&mut self, ty: Ty, sym: u32, tk: u32) -> Def {
        // `<_>::f(x)`: if only one trait here has an `f`, that is meant.
        let open = self.is_var(ty);
        for env in [true, false] {
            if open && env {
                continue;
            }
            let mut hit = Def::NONE;
            let mut l = self.named(sym, ty);
            while let Some((tr, x)) = l.next(self.g) {
                if dk(x) == d::ATYPE || !self.applies(tr, ty, env) {
                    continue;
                }
                // An unstable constant of the library is no reason for doubts.
                let new = |x: Def| dk(x) == d::CONST && crate::collect::unstable_const(self.g, ConstId::of(x), tk);
                if hit.is_some() && !open {
                    if new(x) {
                        continue;
                    }
                    if new(hit) {
                        hit = Def::NONE;
                    }
                }
                if hit.is_some() {
                    fail(
                        tk,
                        if open {
                            "type annotations needed"
                        } else {
                            "multiple applicable items in scope"
                        },
                    );
                }
                hit = x;
            }
            if hit.is_some() {
                return hit;
            }
        }
        if open {
            fail(tk, "type annotations needed");
        }
        Def::NONE
    }
    /// Could two impl headers, each over its own parameters, be the same type?
    pub fn overlap(&mut self, a: Ty, b: Ty) -> bool {
        self.overlap_of(a, b, t::params())
    }
    fn overlap_of(&mut self, a: Ty, b: Ty, n: u32) -> bool {
        self.cut_lt(0);
        self.kept.clear();
        self.ltl.clear();
        let (x, y) = (self.fresh(n), self.fresh(n));
        let (a, b) = (self.inst(a, x), self.inst(b, y));
        // Which lifetimes the types bind does not count.
        self.unify(a, b)
    }
    /// The same for the types of impls with their `Func::igt`: `T` is not `[U]` unless it is `?Sized`.
    pub fn overlap_sized(&mut self, a: (Ty, u32), b: (Ty, u32)) -> bool {
        let n = t::params();
        self.overlap_of(a.0, b.0, n)
            && ![(a.1, 0), (b.1, n as usize)].iter().any(|&(igt, gv)| {
                igt != 0
                    && (0..n as usize).any(|i| {
                        let t = self.ltl[gv + i];
                        t != Ty::NONE && self.unsized_(t) && (i > 63 || self.relaxed_by(igt) >> i & 1 == 0)
                    })
            })
    }
    /// `t` with these types for the parameters. `NONE` if something in it stays open.
    pub(crate) fn with_args(&mut self, t: Ty, args: &[Ty]) -> Ty {
        let (gv, lv, known) = (self.ltl.len(), self.lt.len(), (self.env.len(), self.seenp.len()));
        let waiting = self.pending.len();
        self.ltl.extend(args);
        let t = self.inst(t, gv as u32);
        let t = self.told_by_waiting(t);
        let t = self.norm(t, true);
        // Its variables are gone after this, and so are the bounds that wait for them.
        let t = if t.is_local() { Ty::NONE } else { t };
        self.pending.truncate(waiting);
        self.ltl.truncate(gv);
        self.cut_lt(lv);
        self.cut_env(known.0);
        self.seenp.truncate(known.1);
        t
    }
}
