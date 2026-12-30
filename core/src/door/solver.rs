//! What the solver asks.
use super::*;

impl si::Items for G {
    fn terms(&self) -> &Global {
        &self.answers().terms
    }
    fn envs(&self) -> &Envs {
        &self.answers().envs
    }
    fn known(&self, rules: Rules, mode: Mode) -> &Known {
        &self.answers().known[Known::index(rules, mode)]
    }
    fn allows_objects(&self, id: ids::TraitId) -> bool {
        *self.answers().objects.get(id.0, || {
            let tr = TraitId::at(id.0);
            self.trait_ready(tr);
            let count = self.traits[tr].np;
            let args = if count == 1 {
                t::PARAM0
            } else {
                self.intern_tuple(&(0..count).map(|n| Ty::param(n)).collect::<Vec<_>>())
            };
            let mut all = vec![Bound { tr: tr.into(), args }];
            self.supers(&mut all);
            all.iter().filter(|b| b.tr.is_trait()).all(|b| self.no_dyn(b.tr).is_none())
        })
    }
    fn trait_(&self, id: ids::TraitId) -> Option<&si::Trait> {
        Some(self.answers().traits.get(id.0, || {
            let tr = TraitId::at(id.0);
            let x = self.trait_ready(tr);
            let kinds = Self::only_kinds(self.trait_params(tr));
            let la = x.lang.get();
            let lang = match tr {
                COPY => Some(LangTrait::Copy),
                CLONE => Some(LangTrait::Clone),
                FNONCE => Some(LangTrait::Fn(si::ClosureKind::FnOnce)),
                FNMUT => Some(LangTrait::Fn(si::ClosureKind::FnMut)),
                FN => Some(LangTrait::Fn(si::ClosureKind::Fn)),
                _ => match la {
                    Some(La::TSIZED) => Some(LangTrait::Sized),
                    Some(La::MSIZED | La::PSIZED) => Some(LangTrait::MetaSized),
                    Some(La::FUTURE) => Some(LangTrait::Future),
                    Some(La::ASYNC_ONCE) => Some(LangTrait::AsyncFn(si::ClosureKind::FnOnce)),
                    Some(La::ASYNC_MUT) => Some(LangTrait::AsyncFn(si::ClosureKind::FnMut)),
                    Some(La::ASYNC_FN) => Some(LangTrait::AsyncFn(si::ClosureKind::Fn)),
                    Some(La::ITERATOR) => Some(LangTrait::Iterator),
                    Some(La::FUSED) => Some(LangTrait::FusedIterator),
                    Some(La::AITER) => Some(LangTrait::AsyncIterator),
                    Some(La::COROUTINE) => Some(LangTrait::Coroutine),
                    Some(La::DISCR) => Some(LangTrait::DiscriminantKind),
                    Some(La::POINTEE) => Some(LangTrait::Pointee),
                    Some(La::TUPLE) => Some(LangTrait::Tuple),
                    Some(La::FNPTR) => Some(LangTrait::FnPtr),
                    Some(La::DESTRUCT) => Some(LangTrait::Destruct),
                    Some(La::UNSIZE) => Some(LangTrait::Unsize),
                    Some(La::TRANSMUTE) => Some(LangTrait::Transmute),
                    Some(La::TRYDYN) => Some(LangTrait::TryAsDyn),
                    Some(La::UNPIN) => Some(LangTrait::Unpin),
                    _ => None,
                },
            };
            let mut supers = vec![];
            self.clauses(self.bounds.slice(x.b0, x.ns as usize), &kinds, &mut supers);
            if x.sized {
                supers.extend(self.is_sized(self.answers().terms.make(Kind::Param(0), &[])));
            }
            let mut clauses = supers.clone();
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut clauses);
            let relaxed = |i: u32| x.gt & !GC != 0 && crate::fx::relaxed_in(self, x.gt, 0, i);
            let relaxed = (1..kinds.len().min(64) as u32)
                .filter(|i| relaxed(i - 1))
                .fold(1, |r, i| r | 1 << i);
            self.sized_params(&kinds, relaxed, &mut clauses);
            let is_sized = matches!(lang, Some(LangTrait::Sized | LangTrait::MetaSized));
            let is_auto = x.auto && lang != Some(LangTrait::FnPtr);
            si::Trait {
                is_auto,
                is_coinductive: is_auto || is_sized || x.is_coinductive(),
                is_marker: x.may_overlap(),
                is_implicit: is_sized
                    || matches!(
                        lang,
                        Some(
                            LangTrait::Tuple
                                | LangTrait::Pointee
                                | LangTrait::DiscriminantKind
                                | LangTrait::Destruct
                                | LangTrait::FnPtr
                                | LangTrait::Unsize
                        )
                    ),
                is_fundamental: is_sized || matches!(lang, Some(LangTrait::Fn(_) | LangTrait::AsyncFn(_))),
                // See `allows_objects`.
                is_dyn_compatible: true,
                is_alias: x.is_alias(),
                lang,
                params: kinds,
                supers,
                clauses,
                items: x.t0.run(x.nt).map(|i| ids::AssocId(i.bits())).collect(),
            }
        }))
    }
    fn assoc(&self, id: ids::AssocId) -> Option<&si::Assoc> {
        let it = ATyId::at(id.0);
        if self.opaque(it) {
            return None;
        }
        Some(self.answers().assocs.get(id.0, || {
            let of = self.trait_of(it);
            let tr = self.trait_ready(of);
            let x = &self.atys[it];
            let mut kinds = self.trait_params(of).to_vec();
            let of_trait = kinds.len();
            kinds.extend(self.listed_params(false, &[x.gt]));
            // An `impl Trait` in the result of a trait's fn has the parameters of that fn, and no list of its own.
            let mut kinds = Self::only_kinds(&kinds).into_vec();
            kinds.resize(kinds.len().max(of_trait + x.np as usize), ParamKind::Type);
            let kinds = kinds.into_boxed_slice();
            let w = &self.answers().terms;
            let mut all = vec![];
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut all);
            let me = w.make(Kind::Assoc(id), &self.identity(kinds.len() as u32));
            if !x.rlx {
                all.extend(self.is_sized(me));
            }
            let all = self.elaborated(all);
            // About the type itself, or about one within it.
            let (bounds, inner_bounds): (Vec<Scheme>, Vec<Scheme>) =
                all.into_iter().partition(|c| self.subject(*c) == me);
            let facts = |l: Vec<Scheme>| l.into_iter().map(|fact| self.as_fact(fact)).collect();
            let (bounds, inner_bounds) = (facts(bounds), facts(inner_bounds));
            let mut clauses = vec![];
            self.clauses(self.bounds.slice(x.w0, x.nw as usize), &kinds, &mut clauses);
            if kinds.contains(&ParamKind::Const) {
                let all = crate::fx::parameters(self, self.traits[of].module, [self.traits[of].gt, x.gt], true);
                let of_constant = |(n, param): (usize, &(u32, Option<Ty>))| {
                    let n = w.make(Kind::Param(n as u32), &[]);
                    Some(same(w.make(Kind::ConstHasType, &[n, self.term(param.1?)])))
                };
                clauses.extend(all.iter().enumerate().filter_map(of_constant));
            }
            let lang = if it == OUTPUT {
                Some(LangAssoc::FnOnceOutput)
            } else {
                match tr.lang.get() {
                    Some(La::FUTURE) => Some(LangAssoc::FutureOutput),
                    Some(La::ASYNC_ONCE) if it == tr.t0 => Some(LangAssoc::CallOnceFuture),
                    Some(La::ASYNC_ONCE) => Some(LangAssoc::AsyncFnOutput),
                    Some(La::ASYNC_MUT) => Some(LangAssoc::CallRefFuture),
                    Some(La::POINTEE) => Some(LangAssoc::Metadata),
                    Some(La::DISCR) => Some(LangAssoc::Discriminant),
                    Some(La::COROUTINE) if it == tr.t0 => Some(LangAssoc::CoroutineYield),
                    Some(La::COROUTINE) => Some(LangAssoc::CoroutineReturn),
                    _ => None,
                }
            };
            si::Assoc {
                of: ids::TraitId(of.bits()),
                lang,
                is_type: true,
                params: kinds,
                bounds,
                inner_bounds,
                clauses,
            }
        }))
    }
    fn adt(&self, id: ids::AdtId) -> Option<&si::Adt> {
        let (t, a) = (self.answers(), AdtId::at(id.0));
        Some(self.row_of_type(a, &t.adts, &t.unfinished.0, |x| {
            let kinds = Self::only_kinds(self.adt_kinds(a));
            let mut fields: Vec<Scheme> = vec![];
            for f in self.fields.slice(x.f0, x.nf as usize) {
                let f = same(self.term(f.ty));
                if !fields.contains(&f) {
                    fields.push(f);
                }
            }
            let last = if x.kind == Form::Enum || x.nfields == 0 {
                None
            } else {
                Some(same(self.term(self.fields[x.fields.nth(x.nfields - 1)].ty)))
            };
            let tail = x.tail;
            let may = last.is_some()
                && mods(tail) == 0
                && (tail == t::STR
                    || matches!(self.tys[tail], Tk::Param(_) | Tk::Proj(..) | Tk::Slice(_) | Tk::Dyn(..)));
            let sized = may.then(|| same(self.term(tail)));
            let mut clauses = vec![];
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut clauses);
            self.sized_params(&kinds, self.relaxed_type(a), &mut clauses);
            let lifetimes = self.adt_lifes(a);
            let behind = |x: Scheme| same(self.behind_lifetimes(x.erased, lifetimes));
            self.all_behind(&mut fields, lifetimes);
            self.all_behind(&mut clauses, lifetimes);
            let kinds = self.kinds_with_lifetimes(a, &kinds);
            let sized = sized.map(behind);
            si::Adt {
                is_struct: !x.is_enum(),
                is_phantom: x.is(La::PHANTOM),
                is_manually_drop: x.is(La::MANUALLY),
                has_unsafe_fields: false,
                is_fundamental: x.is(La::BOX) || x.is(La::PIN),
                variances: kinds
                    .iter()
                    .map(|k| {
                        if *k == ParamKind::Const {
                            Variance::Invariant
                        } else {
                            Variance::Covariant
                        }
                    })
                    .collect(),
                params: kinds,
                sized,
                meta_sized: sized,
                discriminant: x.is_enum().then(|| self.term(x.int_type().unwrap_or(t::ISIZE))),
                last: last.map(behind),
                fields,
                clauses,
            }
        }))
    }
    fn opaque(&self, id: ids::OpaqueId) -> Option<&si::Opaque> {
        let it = ATyId::at(id.0);
        if !G::opaque(self, it) {
            return None;
        }
        Some(self.answers().opaques.get(id.0, || {
            let x = &self.atys[it];
            let w = &self.answers().terms;
            let mut bounds = vec![];
            self.clauses(self.bounds.slice(x.b0, x.nb as usize), &[], &mut bounds);
            // All of them name it with the parameters of its fn.
            let me = bounds
                .iter()
                .map(|c| self.subject(*c))
                .find(|of| matches!(w.kind(*of), Kind::Opaque(_)));
            if let Some(me) = me.filter(|_| x.has_size) {
                bounds.extend(self.is_sized(me));
            }
            let (bounds, inner_bounds): (Vec<Scheme>, Vec<Scheme>) =
                self.elaborated(bounds).into_iter().partition(|c| Some(self.subject(*c)) == me);
            let facts = |l: Vec<Scheme>| l.into_iter().map(|fact| self.as_fact(fact)).collect();
            let (bounds, inner_bounds) = (facts(bounds), facts(inner_bounds));
            si::Opaque { hidden: None, bounds, inner_bounds, clauses: vec![] }
        }))
    }
    fn hidden(&self, id: ids::OpaqueId) -> Option<Scheme> {
        self.hidden_behind(id)
    }
    fn signature(&self, id: ids::FnId) -> Option<&si::FnItem> {
        Some(self.answers().fns.get(id, || {
            let f = Door::func(self, id);
            let w = &self.answers().terms;
            let mut l = f.params.clone();
            l.push(f.ret);
            let mut lifetimes = 0;
            let (header, is_callable) = match self.fn_row(id) {
                FnRow::Fn(f) => {
                    let fun = &self.fns[f];
                    let mark = if fun.asyn {
                        t::UNMARKED
                    } else {
                        crate::fx::with_kept(self, false, |fx| fx.sig_mark(f))
                    };
                    if mark != t::UNMARKED {
                        let mut signature = self.list(fun.params).to_vec();
                        signature.push(fun.ret);
                        let pointer = self.term(self.intern(Tk::FnPtr(self.intern_tuple(&signature), mark)));
                        if let Kind::FnPointer(_, count) = w.kind(pointer) {
                            (lifetimes, l) = (count, w.children(pointer).to_vec());
                        }
                    }
                    (terms::header_of(w, fun), !fun.unsaf && !fun.feat)
                }
                FnRow::Constructor(..) => (FnHeader { abi: w.text("Rust"), safe: true, variadic: false }, true),
            };
            let mut clauses = f.needs.clone();
            for n in &f.sized {
                clauses.extend(self.is_sized(w.make(Kind::Param(*n), &[])));
            }
            si::FnItem {
                is_callable,
                signature: same(w.make(Kind::FnPointer(header, lifetimes), &l)),
                clauses,
            }
        }))
    }
    fn coroutine(&self, id: ids::CoroutineId) -> Option<&si::Coroutine> {
        let Some(row) = numbers::row_of_coroutine(id) else {
            return self.answers().coroutines.there(id.0);
        };
        Some(self.answers().foreign_coroutines.get(row.bits(), || {
            let x = &self.clos[row];
            let kind = match x.kind.peek() {
                CloKind::Gen => si::CoroutineKind::Gen,
                CloKind::AsyncGen => si::CoroutineKind::AsyncGen,
                CloKind::Coroutine | CloKind::StaticCoroutine => si::CoroutineKind::Coroutine,
                _ => si::CoroutineKind::Async,
            };
            si::Coroutine {
                kind,
                is_movable: matches!(x.kind.peek(), CloKind::Gen | CloKind::Coroutine),
                hidden: self.list(x.inner.peek()).iter().map(|ty| same(self.term(*ty))).collect(),
            }
        }))
    }
    fn resting(&self, id: ids::CoroutineId) -> Option<&[Scheme]> {
        match numbers::row_of_coroutine(id) {
            Some(_) => si::Items::coroutine(self, id).map(|coroutine| &coroutine.hidden[..]),
            None => self.answers().resting.there(id.0).map(|types| &types[..]),
        }
    }
    fn impl_(&self, id: ids::ImplId) -> &si::Impl {
        let t = self.answers();
        t.impls.get(id, || {
            let w = &t.terms;
            if let ImplRow::Derived(a, tr) = numbers::impl_row(id) {
                let x = &self.adts[a];
                let kinds = Self::only_kinds(self.adt_kinds(a));
                let of = ids::TraitId(tr.bits());
                let own = self.identity(x.np);
                let mut args = vec![w.erased(); self.adt_lifes(a) as usize];
                args.extend(&own);
                let me = w.make(Kind::Adt(ids::AdtId(a.bits())), &args);
                let mut clauses = vec![];
                self.clauses(self.bounds.slice(x.b0, x.nb as usize), &kinds, &mut clauses);
                self.sized_params(&kinds, self.relaxed_type(a), &mut clauses);
                let types = own.iter().zip(&kinds).filter(|x| *x.1 == ParamKind::Type).map(|x| *x.0);
                let asks = self.list(x.asks).iter().map(|ty| self.term(*ty));
                clauses.extend(types.chain(asks).map(|ty| same(w.make(Kind::Trait(of), &[ty]))));
                return si::Impl {
                    krate: self.crate_of_impl(a >= self.base.adts, x.module),
                    of,
                    is_negative: false,
                    is_default: false,
                    is_for_unsized: false,
                    params: kinds,
                    head: same(w.make(Kind::Trait(of), &[me])),
                    clauses,
                    wider: vec![],
                    values: Default::default(),
                };
            }
            let i = TImplId::at(id.0);
            let im = &self.timpls[i];
            let tr = self.trait_ready(im.tr);
            let kinds = self.impl_kinds(i);
            let mut clauses = vec![];
            self.clauses(self.bounds.slice(im.b0, im.nb as usize), &kinds, &mut clauses);
            self.sized_params(&kinds, im.rlx_said(), &mut clauses);
            let mut wider = vec![];
            let mut up = im.par.get();
            while let Some(w) = up {
                wider.push(ids::ImplId(w.bits()));
                up = self.timpls[w].par.get();
            }
            let mut l: Vec<(ids::AssocId, si::AssocValue)> = vec![];
            for n in 0..tr.nt {
                let it = tr.t0.nth(n);
                let at = im.items + tr.nf + tr.nc + n;
                let own = if im.items == 0 {
                    ImplItem::NONE
                } else {
                    self.iitems[at as usize]
                };
                let is_final = !im.dfl || self.iitems[(at + tr.nf + tr.nc + tr.nt) as usize] != ImplItem::DEFAULT;
                let value = if own.is_some() {
                    Some(same(self.term(own.ty())))
                } else {
                    let inherited = wider.iter().find_map(|w| {
                        let w = &self.timpls[TImplId::at(w.0)];
                        (w.items != 0 && self.iitems[(w.items + tr.nf + tr.nc + n) as usize].is_some()).then_some(())
                    });
                    // One of a wider impl speaks of that one's parameters.
                    if inherited.is_some() {
                        continue;
                    }
                    self.atys[it]
                        .hid
                        .get()
                        .map(|ty| same(self.term(self.subst(ty, self.trargs(im.tr, &im.args)))))
                };
                l.push((ids::AssocId(it.bits()), si::AssocValue { value, is_final, is_own: own.is_some() }));
            }
            let of = ids::TraitId(im.tr.bits());
            let head = self.terms_of(self.trargs(im.tr, &im.args));
            let head = w.make(if im.neg { Kind::NotTrait(of) } else { Kind::Trait(of) }, &head);
            let (head, lifetimes) = self.with_own_lifetimes(head, kinds.len() as u32);
            // The own parameters of an associated type come behind all those of the impl.
            for (_, si::AssocValue { value, .. }) in &mut l {
                *value = value.map(|value| same(self.moved_params(value.erased, kinds.len() as u32, lifetimes)));
            }
            let lifetimes = std::iter::repeat_n(ParamKind::Lifetime, lifetimes as usize);
            let kinds = kinds.iter().copied().chain(lifetimes).collect();
            si::Impl {
                krate: self.crate_of_impl(i >= self.base.timpls, self.crate_at(im.tok).root),
                of,
                is_negative: im.neg,
                is_default: false,
                is_for_unsized: false,
                params: kinds,
                head,
                clauses,
                wider,
                values: l.into_iter().collect(),
            }
        })
    }
    fn impls(&self, of: ids::TraitId, head: Option<Head>) -> &Bucket {
        let t = self.answers();
        t.buckets.get((of, head), || {
            let tr = TraitId::at(of.0);
            let old = match head {
                None => Some(ANY),
                Some(Head::Primitive(p)) => Some(type_of(p).bits()),
                Some(Head::Adt(a)) => Some(self.adts[AdtId::at(a.0)].ty.bits()),
                Some(Head::Array) => Some(1 << 25),
                Some(Head::Slice) => Some(1 << 25 | 1),
                Some(Head::Ref(Mutability::Not)) => Some(1 << 25 | 2 + REF),
                Some(Head::Ref(Mutability::Mut)) => Some(1 << 25 | 2 + MUTREF),
                Some(Head::Pointer(Mutability::Not)) => Some(1 << 25 | 2 + CPTR),
                Some(Head::Pointer(Mutability::Mut)) => Some(1 << 25 | 2 + MPTR),
                Some(Head::Tuple(0)) => Some(t::UNIT.bits()),
                Some(Head::Tuple(n)) => Some(1 << 24 | n as u32),
                Some(Head::FnPointer(..)) => Some(1 << 25 | 9),
                Some(Head::Function(_) | Head::Closure(_)) => Some(1 << 25 | 10),
                Some(Head::Dyn(_)) => Some(1 << 25 | 11),
                Some(_) => None,
            };
            let mut b = Bucket::default();
            let terms = Terms::new(&t.terms);
            let mut l = vec![];
            // Today's rows list those for `*const T is !null` under the type that stands for patterns, here they are
            // among those for `*const T`.
            let patterns = Some(self.lang_adt(La::PATTERN)).filter(|a| a.row() != 0);
            let patterns = patterns.map(|a| self.adts[a].ty.bits()).filter(|_| head.is_some());
            for list in old.into_iter().chain(patterns) {
                let mut next = self.first_impl(tr, list & !HEAD);
                while let Some(i) = next {
                    if is_listed(self, &self.timpls[i]) {
                        l.push(i);
                    }
                    next = self.next_impl(i);
                }
            }
            l.sort_unstable();
            for i in l {
                let id = ids::ImplId(i.bits());
                let goal = si::Items::impl_(self, id).head.erased;
                if head.is_none() || Head::of(&terms, terms.child(goal, 0)) == head {
                    b.add(&terms, goal, id);
                }
            }
            if let (COPY | CLONE, Some(Head::Adt(a))) = (tr, head) {
                let a = AdtId::at(a.0);
                if self.adts[a].derive >> tr.bits() & 1 != 0 {
                    let id = numbers::derived_impl(a, tr);
                    let head = si::Items::impl_(self, id).head.erased;
                    b.add(&terms, head, id);
                }
            }
            b
        })
    }
    fn has_special(&self, of: ids::TraitId) -> bool {
        self.answers().special.contains(&of)
    }
    fn lang(&self) -> &si::Lang {
        &self.answers().lang
    }
    fn crate_of(&self, item: ids::Item) -> ids::CrateId {
        let b = &self.base;
        numbers::crate_number(match item {
            ids::Item::Trait(i) => i.0 >= b.traits.bits(),
            ids::Item::Assoc(i) => i.0 >= b.atys.bits(),
            ids::Item::Opaque(i) => i.0 >= b.atys.bits(),
            ids::Item::Adt(i) => i.0 >= b.adts.bits(),
            ids::Item::Function(i) => match self.fn_row(i) {
                FnRow::Fn(f) => f >= b.fns,
                FnRow::Constructor(a, _) => a >= b.adts,
            },
            ids::Item::Impl(i) => match numbers::impl_row(i) {
                ImplRow::OfTrait(i) => i >= b.timpls,
                ImplRow::OfFn(f) => f >= b.fns,
                ImplRow::OfConst(c) => c >= b.consts,
                ImplRow::Derived(a, _) => a >= b.adts,
            },
            _ => true,
        })
    }
    fn name(&self, item: ids::Item) -> String {
        match item {
            ids::Item::Trait(i) => G::name(self, self.traits[TraitId::at(i.0)].name).into(),
            ids::Item::Adt(i) => G::name(self, self.adts[AdtId::at(i.0)].name).into(),
            ids::Item::Assoc(i) => G::name(self, self.atys[ATyId::at(i.0)].name).into(),
            ids::Item::Function(i) => match self.fn_row(i) {
                FnRow::Fn(f) => G::name(self, self.fns[f].name).into(),
                FnRow::Constructor(a, _) => format!("a constructor of {}", G::name(self, self.adts[a].name)),
            },
            _ => format!("{item:?}"),
        }
    }
}
