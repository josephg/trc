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
            let kinds: Box<[ParamKind]> = self.trait_kinds(tr).into();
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
            let mut supers = self.implied_by(tr);
            if x.sized {
                supers.extend(self.is_sized(self.answers().terms.make(Kind::Param(0), &[])));
            }
            let mut clauses = self.schemes(&self.header_of_trait(tr).clauses);
            for above in &supers {
                if !clauses.contains(above) {
                    clauses.push(*above)
                }
            }
            let mut sized = vec![];
            self.sized_by_header(self.header_of_trait(tr), &mut sized);
            let me = self.answers().terms.make(Kind::Param(0), &[]);
            clauses.extend(sized.into_iter().filter(|clause| self.subject(clause.erased) != me));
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
            let kinds: Box<[ParamKind]> = self.assoc_kinds(it).into();
            let w = &self.answers().terms;
            let mut clauses = vec![];
            let mut all = if x.name == s::IMPL {
                let is_it = |kind: Kind| kind == Kind::Assoc(id);
                let of_fn = |f: FnId| self.has_text(f).then(|| self.said_of_unnamed(f, &is_it, &kinds)).flatten();
                let found = tr.f0.run(tr.nf).find_map(of_fn);
                found.map_or(vec![], |(_, said)| said)
            } else {
                let read = declared::Reader::new(self).of_item(it, self.header_of_trait(of));
                let read = declared::read_or_fail(read);
                clauses = self.schemes(&read.needs);
                let mut sized = vec![];
                self.sized_by_header(&read.header, &mut sized);
                let own = self.trait_kinds(of).len();
                let is_own = |of: Term| matches!(w.kind(of), Kind::Param(n) if n as usize >= own);
                clauses.extend(sized.into_iter().filter(|clause| is_own(self.subject(clause.erased))));
                self.schemes(&read.bounds)
            };
            let me = w.make(Kind::Assoc(id), &self.declared_args(&kinds));
            // `trait A where Self::B: C` says so of the item, too.
            let written = w.make(Kind::Assoc(id), &declared::Reader::own_args(self, &kinds));
            for clause in self.schemes(&self.header_of_trait(of).clauses) {
                let clause = if matches!(w.kind(clause.erased), Kind::ForAll(_)) {
                    self.said_for_all(clause, written).unwrap_or(clause)
                } else {
                    clause
                };
                // Or of one of its own items.
                let mut about = self.subject(clause.erased);
                while about != me && matches!(w.kind(about), Kind::Assoc(_)) {
                    about = w.children(about)[0]
                }
                if about == me && !all.contains(&clause) {
                    all.push(clause)
                }
            }
            if !x.rlx && x.name != s::IMPL {
                all.extend(self.is_sized(me));
            }
            let all = self.elaborated(all);
            // About the type itself, or about one within it.
            let (bounds, inner_bounds): (Vec<Scheme>, Vec<Scheme>) =
                all.into_iter().partition(|c| self.subject(c.erased) == me);
            for param in &self.generics_of_item(it, 0).consts {
                let n = w.make(Kind::Param(param.number), &[]);
                clauses.push(same(w.make(Kind::ConstHasType, &[n, param.ty])));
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
        // Not within the row, as in `Door::adt`.
        let written = if self.adts[a].is_written() { self.fields_of_type(a) } else { None };
        Some(self.row_of_type(a, &t.adts, &t.unfinished.0, |x| {
            let kinds = self.kinds_of_type(a);
            let term = |ty: Ty| same(self.numbered(self.term(ty), &kinds));
            let (mut fields, mut last) = (vec![], None);
            let mut clauses = vec![];
            if let Some((header, types)) = written {
                clauses = self.schemes(&header.clauses);
                fields = self.schemes(types);
                last = types.last().map(|ty| self.as_written(*ty));
            } else {
                for f in self.fields.slice(x.f0, x.nf as usize) {
                    last = Some(term(f.ty));
                    fields.extend(last.filter(|f| !fields.contains(f)));
                }
            }
            let last = last.filter(|_| x.kind != Form::Enum);
            let tail = x.tail;
            let may = last.is_some()
                && mods(tail) == 0
                && (tail == t::STR
                    || matches!(self.tys[tail], Tk::Param(_) | Tk::Proj(..) | Tk::Slice(_) | Tk::Dyn(..)));
            let sized = may.then(|| term(tail));
            self.sized_params(&kinds, self.relaxed_type(a), &mut clauses);
            si::Adt {
                is_struct: !x.is_enum(),
                is_phantom: x.is(La::PHANTOM),
                is_manually_drop: x.is(La::MANUALLY),
                has_unsafe_fields: false,
                is_fundamental: self.funda(AdtId::at(id.0)),
                // See `Items::variances` below.
                variances: Box::default(),
                params: kinds,
                sized,
                meta_sized: sized,
                discriminant: x.is_enum().then(|| self.term(x.int_type().unwrap_or(t::ISIZE))),
                last,
                fields,
                clauses,
            }
        }))
    }
    fn variances(&self, id: ids::AdtId) -> &[Variance] {
        self.variances_of_type(AdtId::at(id.0))
    }
    fn opaque(&self, id: ids::OpaqueId) -> Option<&si::Opaque> {
        let it = ATyId::at(id.0);
        if !G::opaque(self, it) {
            return None;
        }
        Some(self.answers().opaques.get(id.0, || {
            let x = &self.atys[it];
            let w = &self.answers().terms;
            let is_it = |kind: Kind| kind == Kind::Opaque(id);
            let of_fn = match x.of.peek().get() {
                Giver::Fn(f) if self.has_text(f) => {
                    // It counts no lifetimes among its parameters.
                    let kinds = self.signature_of_fn(f).header.kinds.iter().copied();
                    let kinds: Vec<ParamKind> = kinds.filter(|kind| *kind != ParamKind::Lifetime).collect();
                    let fun = &self.fns[f];
                    match fun.of_trait() {
                        // What the body of a trait's fn defines: the text says it of the item that stands for it.
                        Some(tr) => {
                            let x = &self.traits[tr];
                            let item = x.t0.run(x.nt).find(|item| self.atys[*item].defines.get() == Some(it));
                            let is_item = |kind: Kind| item.is_some_and(|n| kind == Kind::Assoc(ids::AssocId(n.bits())));
                            let own = self.own_opaques(fun);
                            let in_body = |term: Term| self.result_in_body(term, fun, &own);
                            self.said_of_unnamed(f, &is_item, &kinds).map(|(me, said)| {
                                let said = said.into_iter().map(|clause| same(in_body(clause.erased)));
                                (in_body(me), said.collect())
                            })
                        }
                        None => self.said_of_unnamed(f, &is_it, &kinds),
                    }
                }
                _ => None,
            };
            let (me, bounds) = of_fn.map(|(me, said)| (Some(me), said)).unwrap_or_else(|| {
                let mut said = vec![];
                self.clauses(self.bounds.slice(x.b0, x.nb as usize), &[], &mut said);
                let mut said: Vec<Scheme> = said.into_iter().map(|fact| self.as_fact(fact)).collect();
                // All of them name it with the parameters of its item.
                let me = said.iter().map(|c| self.subject(c.erased)).find(|of| is_it(w.kind(*of)));
                if let Some(me) = me.filter(|_| x.has_size) {
                    said.extend(self.is_sized(me));
                }
                (me, said)
            });
            let (bounds, inner_bounds): (Vec<Scheme>, Vec<Scheme>) =
                self.elaborated(bounds).into_iter().partition(|c| Some(self.subject(c.erased)) == me);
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
            let f_kinds = &f.generics.kinds;
            let (signature, header) = match self.fn_row(id) {
                FnRow::Fn(row) if self.has_text(row) => {
                    let said = self.signature_of_fn(row);
                    let pointer = self.renumbered(said.pointer, &said.header.kinds, f_kinds);
                    (Some(self.as_written(pointer)), terms::header_of(w, &self.fns[row]))
                }
                FnRow::Fn(row) => (None, terms::header_of(w, &self.fns[row])),
                FnRow::Constructor(..) => {
                    (None, FnHeader { abi: w.text("Rust"), safe: true, variadic: false })
                }
            };
            let is_callable = match self.fn_row(id) {
                FnRow::Fn(row) => !self.fns[row].unsaf && !self.fns[row].feat,
                FnRow::Constructor(..) => true,
            };
            let of_row = || {
                let mut parts = f.params.clone();
                parts.push(f.ret);
                same(w.make(Kind::FnPointer(header, 0), &parts))
            };
            let mut clauses = f.needs.clone();
            for n in &f.sized {
                clauses.extend(self.is_sized(w.make(Kind::Param(*n), &[])));
            }
            si::FnItem {
                is_callable,
                signature: signature.unwrap_or_else(of_row),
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
    fn given_by_default_fn(&self, id: ids::AssocId) -> Option<Option<Scheme>> {
        let it = ATyId::at(id.0);
        (self.atys[it].name == s::IMPL).then(|| self.default_of_assoc(it))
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
                let kinds = self.kinds_of_type(a);
                let of = ids::TraitId(tr.bits());
                let me = self.head_of_type(a).me.expect("a type has one");
                let mut clauses = self.demands_of_derive(a, tr);
                self.sized_params(&kinds, self.relaxed_type(a), &mut clauses);
                return si::Impl {
                    krate: self.crate_of_impl(a >= self.base.adts, x.module),
                    of,
                    is_negative: false,
                    is_default: false,
                    is_for_unsized: false,
                    params: kinds,
                    head: self.as_written(w.make(Kind::Trait(of), &[me])),
                    clauses,
                    wider: vec![],
                    values: Default::default(),
                };
            }
            let i = TImplId::at(id.0);
            let im = &self.timpls[i];
            let (kinds, head, clauses) = self.said_by_impl(i);
            let mut wider = vec![];
            let mut up = im.par.get();
            while let Some(w) = up {
                wider.push(ids::ImplId(w.bits()));
                up = self.timpls[w].par.get();
            }
            let of = ids::TraitId(im.tr.bits());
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
                values: Default::default(),
            }
        })
    }
    fn may_transmute(&self, args: &[Term]) -> bool {
        let types = types::Types::new(self, &[]).all(args, &mut |ty| self.settled(ty));
        types.is_ok_and(|types| self.transmutes(self.intern_tuple(&types)))
    }
    fn recursion_limit(&self) -> u16 {
        self.deep() as u16
    }
    fn value_of_impl(&self, id: ids::ImplId, of: ids::AssocId) -> Option<&si::AssocValue> {
        let ImplRow::OfTrait(i) = numbers::impl_row(id) else { return None };
        let value = self.answers().values.get((id, of), || {
            let it = ATyId::at(of.0);
            let _entered = heads::enter(heads::Part::Value(i, it)).unwrap_or_else(|| self.value_is_itself(i, it));
            self.value_said(i, it)
        });
        value.as_ref()
    }
    fn impls(&self, of: ids::TraitId, head: Option<Head>) -> &Bucket {
        let t = self.answers();
        t.buckets.get((of, head), || {
            let tr = TraitId::at(of.0);
            // The solver itself knows that one holds where all that it stands for does.
            if self.traits[tr].is_alias() {
                return Bucket::default();
            }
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
impl G {
    /// In the words of the trait, whose arguments it gets.
    fn default_of_assoc(&self, it: ATyId) -> Option<Scheme> {
        let default = self.atys[it].hid.get();
        default.map(|ty| same(self.numbered(self.term(ty), self.assoc_kinds(it))))
    }
}

impl G {
    /// `for<'a, 'b> Self::Item<'a>: Tr<'b>`, or that of an item of it, as `me`, which is `Self::Item<'x>` with the
    /// parameters of its declaration, says it: `for<'b> Self::Item<'x>: Tr<'b>`. `None`: it is about something else, or
    /// not about all such types. rustc: `remap_gat_vars_and_recurse_into_nested_projections`.
    fn said_for_all(&self, clause: Scheme, me: Term) -> Option<Scheme> {
        let w = &self.answers().terms;
        let Kind::ForAll(count) = w.kind(clause.written) else { return None };
        let inside = w.children(clause.written)[0];
        let mut about = self.subject(inside);
        while w.kind(about) != w.kind(me) {
            if !matches!(w.kind(about), Kind::Assoc(_)) {
                return None;
            }
            about = w.children(about)[0]
        }
        // By lifetime of the `for`: which parameter it stands for.
        let mut is: Vec<Option<Term>> = vec![None; count as usize];
        for (given, own) in w.children(about).iter().zip(w.children(me)) {
            match w.kind(*given) {
                _ if given == own => {}
                Kind::Bound(0, n) if is[n as usize].is_none() => is[n as usize] = Some(*own),
                _ => return None,
            }
        }
        if is.iter().all(Option::is_none) {
            return None;
        }
        let mut left = 0;
        let new: Vec<Result<Term, u16>> = is
            .into_iter()
            .map(|own| {
                own.ok_or_else(|| {
                    left += 1;
                    left - 1
                })
            })
            .collect();
        let mut terms = Terms::new(w);
        let goal = terms.map(inside, &mut |terms, part, depth| match terms.kind(part) {
            Kind::Bound(out, n) if out == depth => Some(match new[n as usize] {
                Ok(own) => own,
                Err(n) => terms.make(Kind::Bound(out, n), &[]),
            }),
            _ => None,
        });
        let goal = if left == 0 {
            goal
        } else {
            terms.make(Kind::ForAll(left), &[goal])
        };
        Some(self.as_written(goal))
    }
    #[cold]
    fn value_is_itself(&self, i: TImplId, it: ATyId) -> ! {
        let im = &self.timpls[i];
        let at = im.written.get().and_then(|id| self.item_in_impl(id, self.atys[it].name));
        let msg = format!("cycle detected when computing type of `{}`", self.name(self.atys[it].name));
        CompileError::new(at.unwrap_or(im.tok), msg).with_code(391).raise()
    }
    /// What the associated type `it` is for impl `i`, by its text or by what the trait says. `None`: an impl that it
    /// specialises has it.
    fn value_said(&self, i: TImplId, it: ATyId) -> Option<si::AssocValue> {
        let im = &self.timpls[i];
        let tr = self.trait_ready(im.tr);
        let n = (0..tr.nt).find(|n| tr.t0.nth(*n) == it)?;
        let at = im.items + tr.nf + tr.nc + n;
        let own = if im.items == 0 {
            ImplItem::NONE
        } else {
            self.iitems[at as usize]
        };
        let is_final = !im.dfl || self.iitems[(at + tr.nf + tr.nc + tr.nt) as usize] != ImplItem::DEFAULT;
        // By the text, as this may be asked before the rows of the items are there.
        let told = im.written.get().filter(|_| !im.shown).and_then(|id| {
            if self.atys[it].name == s::IMPL {
                self.value_of_unnamed(i, id, it)
            } else {
                self.value_in_impl(id, self.atys[it].name)
            }
        });
        let is_own = told.is_some() || own.is_some();
        let value = if told.is_some() {
            told
        } else if own.is_some() {
            // Of a copy for what is behind an opaque type.
            let kinds = &si::Items::impl_(self, ids::ImplId(i.bits())).params;
            let own_lifetimes = self.own_life_count(it);
            let value = self.numbered(self.term(own.ty()), kinds);
            Some(same(self.moved_params(value, kinds.len() as u32, own_lifetimes)))
        } else {
            let says_it = |w: TImplId| {
                let w = &self.timpls[w];
                w.items != 0 && self.iitems[(w.items + tr.nf + tr.nc + n) as usize].is_some()
            };
            // One of a wider impl speaks of that one's parameters.
            if std::iter::successors(im.par.get(), |w| self.timpls[*w].par.get()).any(says_it) {
                return None;
            }
            self.default_of_assoc(it).or_else(|| self.default_of_unnamed(it))
        };
        Some(si::AssocValue { value, is_final, is_own })
    }
}
