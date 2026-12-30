//! Which type has which trait: `holds` and `select` for types without parameters, `follows` with bounds in scope,
//! `auto`.
use crate::fail::Unmet;
use crate::unmet::Step;
use crate::{glob::*, util::*};

thread_local!(static GOALS: std::cell::RefCell<Vec<(TraitId, Ty)>> = const { std::cell::RefCell::new(vec![]) });
/// One level more in what a thread counts, until it is dropped: also if an error leaves it that is caught.
pub struct Nest(&'static std::thread::LocalKey<std::cell::Cell<u32>>);
impl Nest {
    #[inline]
    pub fn on(of: &'static std::thread::LocalKey<std::cell::Cell<u32>>) -> Nest {
        of.set(of.get() + 1);
        Nest(of)
    }
}
impl Drop for Nest {
    #[inline]
    fn drop(&mut self) {
        self.0.set(self.0.get() - 1);
    }
}
impl G {
    /// Does concrete type `t` have `Copy`, or `Clone`? Both are kept with the type.
    pub fn builtin(&self, tr: TraitId, t: Ty) -> bool {
        if mods(t) != 0 {
            return self.deref(t).0 != MUTREF;
        }
        debug_assert!(tr == COPY || tr == CLONE);
        let nature = self.nature(t);
        if let Some(has) = nature.has_builtin(tr) {
            return has;
        }
        let bit = |tr: TraitId| (self.sel(tr, t).im.is_some() as u8) << tr.bits();
        let has = bit(COPY) | bit(CLONE);
        self.set_nature(t, nature.and(Nature::asked(has))); // racing workers write the same
        has >> tr.bits() & 1 != 0
    }
    /// Does an impl say if `t` has `Copy` or `Clone`?
    pub fn by_hand(&self, tr: TraitId, t: Ty) -> bool {
        self.adt(t).is_some_and(|a| {
            a.derive >> (HAND + tr.bits()) & 1 != 0 && (a.derive >> tr.bits() & 1 == 0 || self.odd_arg(t))
        })
    }
    /// Has `t` an argument without a size? `derive` says nothing of such a type, so an impl may.
    #[cold]
    pub fn odd_arg(&self, t: Ty) -> bool {
        let Some(Tk::App(_, a)) = self.itself(t) else {
            return false;
        };
        self.list(a)
            .iter()
            .any(|x| *x == t::STR || mods(*x) == 0 && matches!(self.itself(*x), Some(Tk::Slice(_) | Tk::Dyn(..))))
    }
    #[inline]
    pub fn is_auto(&self, tr: impl Into<Asks>) -> bool {
        tr.into().as_trait().is_some_and(|tr| tr >= NBT && self.traits[tr].auto)
    }
    /// Is this trait one of those that all types implement, or all tuples, without anyone saying so? With what `La`
    /// that is.
    pub fn innate(&self, tr: TraitId) -> Option<La> {
        let l = self.traits[tr].lang;
        [La::POINTEE, La::DISCR, La::TUPLE, La::DESTRUCT, La::TRYDYN]
            .into_iter()
            .find(|x| l.is(*x))
    }
    /// Is this `FnPtr`, which exactly the fn pointers implement?
    pub fn fn_ptr_trait(&self, tr: TraitId) -> bool {
        self.traits[tr].is(La::FNPTR)
    }
    /// The error where `t: tr` does not hold.
    #[cold]
    pub fn unmet(&self, site: Written, tr: TraitId, t: Ty) -> CompileError {
        self.unmet_for(site, tr, t, vec![], &[])
    }
    /// The same, where `outer` stands between that and what was asked for.
    #[cold]
    pub fn unmet_for(&self, site: Written, tr: TraitId, t: Ty, outer: Vec<Step>, env: &[Bound]) -> CompileError {
        let first = tr;
        let mut why = self.innermost(tr, t, env);
        why.steps.extend(outer);
        let borrowed = crate::unmet::borrowed_instead(self, site, &mut why, env);
        let inner = if borrowed.is_none() {
            crate::unmet::inner_value(self, site, &why)
        } else {
            None
        };
        let crate::unmet::Innermost { goal, steps, root } = why;
        // Of the same type rustc says what was asked for in the first place: `String: Pattern`, not `String: FnMut`.
        let (tr, t) = root.map_or((goal.tr, goal.args), |root| (root.tr, root.args));
        let mut l = if t.is_local() { t::UNIT } else { self.trargs(tr, &t)[0] };
        if let (0, Tk::Proj(it, a)) = (mods(l), self.kind(l)) {
            if self.opaque(it) && shown() && !self.hasp(a) && self.atys[it].hid.get().is_some() {
                l = self.reveal(it, a);
            }
        }
        let co = self.coro(l).map(|c| {
            if self.clos[c.0].kind.peek() == CloKind::Async {
                "future"
            } else {
                "coroutine"
            }
        });
        match (self.name(self.traits[tr].name), co) {
            ("Send", Some(n)) => CompileError::on(site, format!("{n} cannot be sent between threads safely")),
            ("Sync", Some(n)) => CompileError::on(site, format!("{n} cannot be shared between threads safely")),
            _ => {
                let error_for = |tr: TraitId, me: Ty, args: &Ty| {
                    let args = if args.is_local() {
                        &[]
                    } else {
                        &self.trargs(tr, args)[1..]
                    };
                    let names = self
                        .written_args(tr, me, args)
                        .iter()
                        .map(|x| self.tyname(*x))
                        .collect::<Vec<_>>();
                    self.unmet_error(site, tr, &self.tyname(me), &names)
                };
                let mut e = error_for(tr, l, &t);
                // The outermost of the types that hold one another.
                let around = steps.iter().map_while(|step| match step {
                    Step::Within(ty) => Some(*ty),
                    Step::Impl(_) => None,
                });
                let around = around.last().map(|ty| self.tyname(ty));
                if let Some(around) = around.as_ref().filter(|_| e.msg.ends_with("is not satisfied")) {
                    e.msg += &format!(" in `{around}`");
                }
                let more = e.more.get_or_insert_default();
                more.begins = inner;
                if let Some(told) = more.unmet.take() {
                    let mut unmet = told.clone();
                    if root.is_some() {
                        let of_goal = error_for(goal.tr, l, &goal.args).more.and_then(|more| more.unmet);
                        unmet = Unmet { told: Some(Box::new(told)), ..of_goal.unwrap_or(unmet) };
                    }
                    more.unmet = Some(Unmet {
                        me: Some(l),
                        asked: first,
                        within: around,
                        borrowed,
                        chain: self.notes_of_steps(l, &steps),
                        argument: inner.and(site.token()),
                        ..unmet
                    });
                }
                e
            }
        }
    }
    /// Is `args: tr` true for concrete types?
    pub fn holds(&self, tr: Asks, args: Ty, _depth: u32) -> bool {
        match tr.as_trait() {
            Some(of) if of == COPY || of == CLONE => self.builtin(of, args),
            Some(of) => self.sel(of, args).im.is_some(),
            None => {
                let (a, t) = self.pair(args);
                self.try_proj(tr.expect_item(), a) == Some(t)
            }
        }
    }
    /// The fns of this crate.
    pub fn own_fns(&self) -> impl DoubleEndedIterator<Item = FnId> + ExactSizeIterator + Clone + use<> {
        (self.base.fns.row()..self.fns.len()).map(FnId::new)
    }
    /// The type aliases of this crate.
    pub fn own_aliases(&self) -> impl DoubleEndedIterator<Item = AliasId> + ExactSizeIterator + Clone + use<> {
        (self.base.aliases.row()..self.aliases.len()).map(AliasId::new)
    }
    /// The impls of traits of this crate.
    pub fn own_timpls(&self) -> impl DoubleEndedIterator<Item = TImplId> + ExactSizeIterator + Clone + use<> {
        (self.base.timpls.row()..self.timpls.len()).map(TImplId::new)
    }
    /// The closures of this crate that there are by now.
    pub fn own_clos(&self) -> impl DoubleEndedIterator<Item = CloId> + ExactSizeIterator + Clone + use<> {
        (self.base.clos.row()..self.clos.len()).map(CloId::new)
    }
    /// The associated types and `impl Trait`s of this crate that there are by now.
    pub fn own_atys(&self) -> impl DoubleEndedIterator<Item = ATyId> + ExactSizeIterator + Clone + use<> {
        (self.base.atys.row()..self.atys.len()).map(ATyId::new)
    }
    /// The structs, enums and unions of this crate.
    pub fn own_adts(&self) -> impl DoubleEndedIterator<Item = AdtId> + ExactSizeIterator + Clone + use<> {
        (self.base.adts.row()..self.adts.len()).map(AdtId::new)
    }
    /// The struct or enum that is `l`, where the core is known to have it.
    #[inline]
    pub fn lang_adt(&self, l: La) -> AdtId {
        AdtId::at(self.lang[l as usize].peek())
    }
    /// Is `a` the struct or enum `l`?
    #[inline(always)]
    pub fn is_lang(&self, a: AdtId, l: La) -> bool {
        a.bits() == self.lang[l as usize].peek()
    }
    /// The constants of this crate.
    pub fn own_consts(&self) -> impl DoubleEndedIterator<Item = ConstId> + ExactSizeIterator + Clone + use<> {
        (self.base.consts.row()..self.consts.len()).map(ConstId::new)
    }
    /// The traits of this crate.
    pub fn own_traits(&self) -> impl DoubleEndedIterator<Item = TraitId> + ExactSizeIterator + Clone + use<> {
        (self.base.traits.row()..self.traits.len()).map(TraitId::new)
    }
    /// The trait that is `l`, if the core has it.
    #[inline]
    pub fn lang_trait(&self, l: La) -> Option<TraitId> {
        let row = self.lang[l as usize].peek();
        (row != 0).then(|| TraitId::at(row))
    }
    /// The same where it does not matter: `COPY` if there is none.
    #[inline]
    pub fn lang_tr(&self, l: La) -> TraitId {
        TraitId::at(self.lang[l as usize].peek())
    }
    /// The impl that proves `args: tr` for concrete types, if any.
    pub fn select(&self, tr: TraitId, args: Ty, _depth: u32) -> Option<Chosen> {
        let s = self.sel(tr, args);
        let Proof::Impl(im) = s.im.get() else { return None };
        Some(Chosen { im, iargs: self.known(s.iargs), args })
    }
    #[inline]
    fn sel(&self, tr: TraitId, args: Ty) -> Sel {
        let h = mix((tr.bits() as u64) << 32 | args.bits() as u64, 0x9E37_79B9_7F4A_7C15);
        let eq = |i: u32| {
            let x = &self.sels[i as usize];
            (x.tr, x.args) == (tr, args)
        };
        if let Some(i) = self.selmap.find(h, eq) {
            return self.sels[i as usize];
        }
        /// What this thread asks for, each for the one before; also after an error.
        struct Asked;
        impl Drop for Asked {
            fn drop(&mut self) {
                GOALS.with_borrow_mut(|goals| goals.pop());
            }
        }
        GOALS.with_borrow_mut(|goals| goals.push((tr, args)));
        let asked = Asked;
        let s = self.proof_of(tr, args);
        drop(asked);
        // A no is not the last word before all impls are read, nor before it is known what is behind opaque types.
        if s.im.is_some() || self.ready.peek() > 1 && (shown() || !self.hasj(args) && !self.hasc(args)) {
            self.selmap.add(h, eq, || self.sels.push(s));
        }
        s
    }
    /// What the impl selected by `s` has or inherits for item `k` of the trait, perhaps `NONE`, and the
    /// arguments of the impl that it is in.
    #[inline]
    pub fn slot(&self, s: &Chosen, k: u32) -> (ImplItem, Ty) {
        let im = &self.timpls[s.im];
        let v = self.iitems[(im.items + k) as usize];
        match im.par.get() {
            Some(p) if v.is_none() => self.inherited(p, s, k),
            _ => (v, s.iargs),
        }
    }
    #[cold]
    #[inline(never)]
    fn inherited(&self, p: TImplId, s: &Chosen, k: u32) -> (ImplItem, Ty) {
        let (p, v) = self.climb(p, k);
        if v.is_none() {
            return (ImplItem::NONE, s.iargs);
        }
        let b = self.args_of_impl(p, s.args, true).expect("the other specializes it");
        (v, self.known(self.intern_tuple(&b)))
    }
    /// The first impl with item `k` from impl `p` upwards, and the item, if there is one.
    pub fn climb(&self, mut p: TImplId, k: u32) -> (TImplId, ImplItem) {
        loop {
            let im = &self.timpls[p];
            let v = self.iitems[(im.items + k) as usize];
            match im.par.get() {
                Some(up) if v.is_none() => p = up,
                _ => return (p, v),
            }
        }
    }
    /// Is item `k` of an impl `default`?
    pub fn is_default(&self, im: &TImpl, k: u32) -> bool {
        im.part
            || im.dfl && {
                let t = &self.traits[im.tr];
                self.iitems[(im.items + t.nf + t.nc + t.nt + k) as usize].is_some()
            }
    }
    /// Is this thread in the middle of a search for the impl for `args: tr`?
    #[cold]
    pub fn is_sought(&self, tr: TraitId, args: Ty) -> bool {
        GOALS.with_borrow(|goals| goals.contains(&(tr, args)))
    }
    /// A wrong object type may be why.
    #[cold]
    pub fn too_deep(&self, tr: TraitId, args: Ty) -> ! {
        self.check_dyns();
        fail(0, format!("overflow evaluating the requirement `{}`", self.brname(tr.into(), args)))
    }
    pub fn coind(&self, tr: impl Into<Asks>) -> bool {
        tr.into().as_trait().is_some_and(|tr| self.traits[tr].is_coinductive())
    }
    pub fn brname(&self, tr: Asks, args: Ty) -> String {
        if !tr.is_trait() {
            let (a, t) = self.pair(args);
            return format!("{} == {}", self.tyname(self.intern(Tk::Proj(tr.expect_item(), a))), self.tyname(t));
        }
        let l = if args.is_local() {
            &[]
        } else {
            self.trargs(tr.expect_trait(), &args)
        };
        let n = self.name(self.traits[tr.expect_trait()].name);
        match l {
            [] => n.into(),
            [s] => format!("{}: {n}", self.tyname(*s)),
            [s, r @ ..] => format!(
                "{}: {n}<{}>",
                self.tyname(*s),
                r.iter().map(|x| self.tyname(*x)).collect::<Vec<_>>().join(", ")
            ),
        }
    }
    /// Is `t` the type `s`, or that of its last field, or the last field of that and so on?
    #[cold]
    pub fn ends_in(&self, mut s: Ty, t: Ty) -> bool {
        // A struct has a size only if its last field has one.
        while s != t {
            if s.is_local() || s.is_prim() || mods(s) != 0 {
                return false;
            }
            s = self.tail_type(s);
        }
        true
    }
    /// Does one of these bounds say that `t` is `Sized`?
    #[cold]
    pub fn asks_size(&self, t: Ty, l: &[Bound]) -> bool {
        l.iter().any(|b| {
            b.tr.is_trait()
                && self.ends_in(self.bself(b), t)
                && (b.tr == self.lang_tr(La::TSIZED) || self.self_sized(b.tr.expect_trait()))
        })
    }
    /// Must what implements `tr` be `Sized`?
    pub fn self_sized(&self, tr: TraitId) -> bool {
        let t = &self.traits[tr];
        tr <= CLONE
            || t.sized
            || self
                .bounds
                .slice(t.b0, t.ns as usize)
                .iter()
                .any(|b| b.tr.is_trait() && self.self_sized(b.tr.expect_trait()))
    }
    /// Does type `t`, in a trait, hold `Self` by value, or is it `Self` if `top`?
    pub fn holds_self(&self, t: Ty, top: bool) -> bool {
        if t == Ty::NONE || t.is_local() || !self.hasp(t) {
            return false;
        }
        if t.base() == t::PARAM0 {
            return top && mods(t) == 0;
        }
        match self.kind(t) {
            Tk::Array(e, _) | Tk::Slice(e) => self.holds_self(e, true),
            Tk::Ptr(e) => self.holds_self(e, false),
            Tk::App(d, a) => (0..a.len()).any(|i| {
                let x = self.list(a)[i as usize];
                self.holds_self(x, false) || self.holds_self(x, true) && !crate::fx::relaxed(self, d, i)
            }),
            Tk::Tuple(a) => {
                (0..a.len()).any(|i| self.holds_self(self.list(a)[i as usize], i + 1 != a.len() || top && mods(t) == 0))
            }
            Tk::Dyn(_, args, _) | Tk::FnPtr(args, _) => {
                self.tuple_of(args).iter().any(|arg| self.holds_self(*arg, false))
            }
            _ => false,
        }
    }
    /// What a call of trait fn `f` with concrete arguments (a tuple type) calls.
    pub fn resolve(&self, f: FnId, args: Ty, depth: u32) -> CodeRef {
        let (m, l) = self.resolved(f, args);
        if l == Ty::NONE {
            self.plain_fn(m.expect_fn().into())
        } else {
            self.instance_code(m, l, depth)
        }
    }
    /// The definition that trait fn `f` applied to `args` means, and its arguments, `NONE` if it has none.
    pub fn resolved(&self, f: FnId, args: Ty) -> (CallableBits, Ty) {
        let Some(Tk::Tuple(a)) = self.itself(args) else {
            unreachable!()
        };
        let l = self.list(a);
        let tr = self.fns[f].home.expect_trait();
        let t = self.traits[tr];
        let f = if f == FCLONE { t.f0 } else { f };
        let (own, rest) = l.split_at(t.np as usize);
        let ta = if t.np == 1 { own[0] } else { self.intern_tuple(own) };
        if let Some((c, a)) = self.flows(tr, ta) {
            return if f == t.f0 {
                (CallableBits::closure(c), a)
            } else {
                (f.into(), args)
            };
        }
        if tr == CLONE && !self.by_hand(CLONE, ta) {
            return if f == t.f0 {
                (FCLONE.into(), ta)
            } else {
                (f.into(), args)
            };
        }
        if t.auto && self.fn_ptr_trait(tr) && self.holds(tr.into(), ta, 0) {
            let f0 = &self.fns[f];
            return if f0.has_body() {
                (f.into(), args)
            } else {
                (FADDR.into(), f0.ret)
            };
        }
        if is_fn_trait(tr) && self.callable(l[0]).is_some() {
            return (FSPREAD.into(), self.intern_tuple(&[l[0], l[1], fn_rank(tr).tag()]));
        }
        if let Some(by) = self.async_rank(tr).filter(|_| self.called_async(tr, ta).is_some()) {
            // By reference its own coroutine is wanted, and not that of the traits `Fn`.
            return (FSPREAD.into(), self.intern_tuple(&[l[0], l[1], by.tag(), t::UNIT]));
        }
        let Some(s) = self.select(tr, ta, 0) else {
            if self.virt(tr, ta) || t.is(La::TRANSMUTE) {
                return (f.into(), args);
            }
            self.unmet(Written::NOWHERE, tr, ta).raise()
        };
        let (m, iargs) = self.slot(&s, f.behind(t.f0));
        if m.is_none() {
            return (f.into(), args);
        }
        let Some(Tk::Tuple(a)) = self.itself(iargs) else {
            unreachable!()
        };
        if a.is_empty() && rest.is_empty() {
            return (FnId::of(m.def()).into(), Ty::NONE);
        }
        (
            FnId::of(m.def()).into(),
            if rest.is_empty() {
                iargs
            } else {
                self.intern_tuple(Few::new().fill(self.list(a).iter().chain(rest).copied()))
            },
        )
    }
    /// The definition, with its arguments, of const `c` applied to `args`.
    pub fn resolve_const(&self, c: ConstId, args: Ty) -> (ConstId, Ty) {
        let k = &self.consts[c];
        if k.home.as_trait().is_none() {
            return (c, args);
        }
        let tr = k.home.expect_trait();
        let Some(Tk::Tuple(a)) = self.itself(args) else {
            unreachable!()
        };
        let ta = if k.np == 1 { self.list(a)[0] } else { args };
        let Some(s) = self.select(tr, ta, 0) else {
            self.unmet(Written::NOWHERE, tr, ta).raise()
        };
        let (m, iargs) = self.slot(&s, self.iitem(c.def(), tr));
        if m.is_none() {
            (c, args)
        } else {
            (ConstId::of(m.def()), iargs)
        }
    }
    /// Does impl `im` not need item `k` of its trait, as that is `where Self: Sized` and its type has no size?
    #[cold]
    pub fn skips(&self, im: &TImpl, k: u32) -> bool {
        let t = &self.traits[im.tr];
        (if k < t.nf {
            self.fns[t.f0.nth(k)].sized
        } else if k < t.nf + t.nc {
            false
        } else {
            self.atys[t.t0.nth(k - t.nf - t.nc)].sized
        }) && self.no_size(self.trargs(im.tr, &im.args)[0])
    }

    /// Those of the crates below come first.
    pub fn impl_at(&self, i: WrittenId) -> &Impl {
        if i < self.base.impls {
            &self.lib_impls[ImplId::at(i.bits())]
        } else {
            &self.impls[ImplId::at(i.behind(self.base.impls))]
        }
    }
    pub fn items(&self, im: &Impl) -> &[(u32, Def, ModId)] {
        self.assoc.slice(im.items as usize, im.n as usize)
    }
}

impl G {
    /// Has struct, enum or union `adt` an impl of `tr` of its own, for whatever arguments?
    pub fn is_implemented(&self, tr: TraitId, adt: &Adt) -> bool {
        let is_for = |i: TImplId| {
            self.adt(self.trargs(tr, &self.timpls[i].args)[0])
                .is_some_and(|of| of.ty == adt.ty)
        };
        tr <= CLONE && adt.derive >> tr.bits() & 1 != 0 || self.impls_of(tr).into_iter().any(is_for)
    }
}
