//! The parameters of items and what is asked of them. Lifetimes are counted among them everywhere, as in rustc: those of
//! the impl or trait, then the item's own, and in each of the two lists the lifetimes first. A lifetime that each call of
//! a fn chooses anew has no number.
use super::declared::Header;
use super::*;
use derust_traits::term::Flags;

impl G {
    /// Of the lists at these `<`, names and kinds. `me`: the first is the `Self` of a trait.
    pub(super) fn listed_params(&self, me: bool, lists: &[u32]) -> Vec<(u32, ParamKind)> {
        let mut l = vec![];
        if me {
            l.push((s::SELFTY, ParamKind::Type));
        }
        for q in lists.iter().filter(|q| **q & !GC != 0) {
            self.generics(*q, |sym, at| {
                let is_const = self.tok(at - 1) == kw(s::CONST);
                l.push((sym, if is_const { ParamKind::Const } else { ParamKind::Type }))
            });
        }
        l
    }
    /// The parameters of an item with this header, and the types of those that are constants. `lists`: where the item's
    /// own ones stand, and those of its impl. `of_trait`: it is in that trait.
    pub(super) fn generics_by(&self, header: &Header, module: ModId, of_trait: Option<TraitId>, lists: &[u32]) -> bi::Generics {
        let mut consts = vec![];
        if header.kinds.contains(&ParamKind::Const) {
            if let Some(tr) = of_trait {
                consts.extend_from_slice(&self.listed_generics(Defaults::Trait(ids::TraitId(tr.bits()))).consts)
            }
            consts.extend(declared::read_or_fail(declared::Reader::new(self).consts_among(header, module, lists)))
        }
        bi::Generics { kinds: header.kinds.clone().into(), outer: 0, unnamed: 0, consts: consts.into() }
    }
    /// All parameters of a trait in their order: `Self`, its lifetimes, then the others.
    pub(super) fn trait_kinds(&self, tr: TraitId) -> &[ParamKind] {
        self.answers().trait_kinds.get(tr.bits(), || {
            let lifetimes = self.lifes_of(self.traits[tr].lt).map(|_| ParamKind::Lifetime);
            let others = self.trait_params(tr).iter().map(|param| param.1);
            let me = others.clone().take(1);
            me.chain(lifetimes).chain(others.skip(1)).collect()
        })
    }
    /// Those of an associated type: the trait's, then its own, of which the lifetimes come first. One that stands for an
    /// `impl Trait` in the result of a trait's fn has the parameters of that fn.
    pub(super) fn assoc_kinds(&self, it: ATyId) -> &[ParamKind] {
        self.answers().assoc_kinds.get(it.bits(), || {
            let (x, tr) = (&self.atys[it], self.trait_of(it));
            if x.name == s::IMPL {
                let f = self.fn_around(&self.traits[tr], x).filter(|f| self.has_text(*f));
                return f.map_or(vec![], |f| self.signature_of_fn(f).header.kinds.clone());
            }
            let mut kinds = self.trait_kinds(tr).to_vec();
            kinds.extend((0..self.own_life_count(it)).map(|_| ParamKind::Lifetime));
            kinds.extend(self.listed_params(false, &[x.gt]).iter().map(|param| param.1));
            kinds
        })
    }
    /// What a trait gets, `Self` first, by today's list of its arguments.
    pub(super) fn trait_args(&self, tr: TraitId, args: &Ty) -> Vec<Term> {
        self.trargs(tr, args).iter().map(|ty| ty.term()).collect()
    }
    /// The item for its own parameters, with erased lifetimes.
    pub(super) fn declared_args(&self, kinds: &[ParamKind]) -> Vec<Term> {
        let w = &self.terms;
        let own = |(n, kind): (u32, &ParamKind)| match kind {
            ParamKind::Lifetime => w.erased(),
            _ => w.make(Kind::Param(n), &[]),
        };
        (0..).zip(kinds).map(own).collect()
    }
    pub(super) fn adt_kinds(&self, a: AdtId) -> &[(u32, ParamKind)] {
        self.answers()
            .type_params
            .get(a.bits(), || self.listed_params(false, &[self.adts[a].gt]))
    }
    /// All parameters of a type.
    pub(super) fn kinds_of_type(&self, a: AdtId) -> Box<[ParamKind]> {
        let lifetimes = std::iter::repeat_n(ParamKind::Lifetime, self.adt_lifes(a) as usize);
        lifetimes.chain(self.adt_kinds(a).iter().map(|param| param.1)).collect()
    }
    /// The type that an impl made by `#[derive]` is for.
    pub(super) fn type_derived(&self, i: TImplId) -> AdtId {
        let im = &self.timpls[i];
        let me = self.trargs(im.tr, &im.args)[0];
        crate::impls::adt_no(self, me).expect("what derives is a struct, enum or union")
    }
    /// `Self` as the declaration of a type says it.
    pub(super) fn declared_type(&self, a: AdtId) -> Term {
        let args = self.declared_args(&self.kinds_of_type(a));
        self.terms.make(Kind::Adt(ids::AdtId(a.bits())), &args)
    }
    /// `Self` and the parameters of a trait.
    pub(super) fn trait_params(&self, tr: TraitId) -> &[(u32, ParamKind)] {
        let read = || self.listed_params(true, &[self.traits[tr].gt]);
        self.answers().trait_params.get(tr.bits(), read)
    }
    /// Bounds of an item with the parameters `kinds`, without the two marks of a constant parameter.
    pub(super) fn clauses(&self, l: &[Bound], kinds: &[ParamKind], out: &mut Vec<Scheme>) {
        let w = &self.terms;
        let mut add = |goal: Term| {
            // The row does not say that there was a `for<..>`, but what that binds is still in it.
            let goal = if w.is_open(goal) {
                let mut all = [goal];
                let named = Terms::new(w).in_order(&mut all).len() as u16;
                w.make(Kind::ForAll(named), &all)
            } else {
                goal
            };
            if !out.iter().any(|c| c.erased == goal) {
                out.push(same(goal));
            }
        };
        for b in l {
            let goal = match b.tr.get() {
                Asked::Trait(tr) => {
                    let is_mark = (tr == COPY || tr == CLONE)
                        && b.args.is_param()
                        && kinds.get(b.args.param_number() as usize) == Some(&ParamKind::Const);
                    if is_mark {
                        continue;
                    }
                    let (id, args) = (ids::TraitId(tr.bits()), self.trait_args(tr, &b.args));
                    // `trait A = B + C;` is not known to the solver: who asks for `A` asks for these.
                    if self.traits[tr].is_alias() {
                        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
                        for c in &si::Items::trait_(self, id).expect("each has a row").clauses {
                            add(asker.instantiate(*c, &args));
                        }
                        continue;
                    }
                    w.make(Kind::Trait(id), &args)
                }
                Asked::Item(it) => {
                    let (of, is) = self.pair(b.args);
                    // The associated type as it is written, then what it is.
                    debug_assert!(matches!(w.kind(of.term()), Kind::Assoc(id) if id.0 == it.bits()));
                    w.make(Kind::Equal, &[of.term(), is.term()])
                }
                Asked::Operator(_) => continue,
            };
            add(goal);
        }
    }
    /// Something that is known. Today's rows do not say which lifetimes in it a `for<..>` binds, and which are those of
    /// something outside, so it is taken to hold for all: that is too much for some, which only a borrow checker sees,
    /// and never too little. A demand stays as it is.
    /// `me`: whose own arguments keep their lifetimes, which are parameters here.
    pub(super) fn as_fact(&self, fact: Scheme, me: &dyn Fn(Kind) -> bool) -> Scheme {
        let mut count = 0;
        let general = Terms::new(&self.terms).map(fact.written, &mut |terms, part, depth| {
            if me(terms.kind(part)) {
                let own = |(n, arg): (u32, &Term)| match terms.kind(*arg) {
                    Kind::Erased => self.terms.make(Kind::Named(n), &[]),
                    _ => *arg,
                };
                let args: Vec<Term> = (0..).zip(terms.children(part)).map(own).collect();
                return Some(terms.make(terms.kind(part), &args));
            }
            (terms.kind(part) == Kind::Erased).then(|| {
                count += 1;
                terms.make(Kind::Bound(depth, count - 1), &[])
            })
        });
        if count == 0 {
            return Scheme { written: general, ..fact };
        }
        Scheme { written: self.terms.make(Kind::ForAll(count), &[general]), ..fact }
    }
    /// The bounds in scope of a body, with what their associated types are, as in rustc: in an impl with `type Item =
    /// u8` the bound `F: Fn(Self::Item)` is one on `Fn(u8)`. What can't be told, or hangs on a lifetime of a `for`,
    /// stays.
    pub(super) fn with_types_resolved(&self, mut clauses: Vec<Scheme>) -> Vec<Scheme> {
        let t = self.answers();
        let has_types = |c: &Scheme| self.terms.has(c.erased, Flags::ASSOC);
        if !clauses.iter().any(has_types) {
            return clauses;
        }
        let env = t.envs.add(&self.terms, clauses.clone());
        for clause in clauses.iter_mut().filter(|c| has_types(c)) {
            let new = self.with_types_told(clause.erased, env);
            if new != clause.erased {
                let written = self.with_types_told(clause.written, env);
                let is_known = Asker::new(self, Rules::Old, Mode::Check).terms.erase(written) == new;
                *clause = if is_known { Scheme { erased: new, written } } else { same(new) }
            }
        }
        // `T::Item: Bound<'a>` may say now what `T: Bound<'a>` says: once is enough, or neither would be chosen.
        let mut seen = rustc_hash::FxHashSet::default();
        clauses.retain(|c| seen.insert(*c));
        clauses
    }
    /// A goal with what the associated types in it are, as far as this can be told: `env` says what is known. What `<T
    /// as Trait>::Item == u8` is about stays as it is.
    pub(super) fn with_types_told(&self, whole: Term, env: ids::EnvId) -> Term {
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let inside = asker.terms.inside_for(whole);
        let about = match self.terms.kind(inside) {
            Kind::Equal => Some(self.terms.children(inside)[0]),
            _ => None,
        };
        let mut found = vec![];
        asker.terms.visit(whole, &mut |part| {
            let is_type = matches!(self.terms.kind(part), Kind::Assoc(_)) && Some(part) != about;
            if is_type && !self.terms.has(part, Flags::SLOT) && !found.contains(&part) {
                found.push(part)
            }
            !is_type
        });
        let known: Vec<(Term, Term)> = found
            .into_iter()
            .filter_map(|part| {
                let mut open = vec![];
                let is = asker.normalize(part, &Pending::new(part, env), &mut open);
                (open.is_empty() && !is.is_local()).then_some((part, is))
            })
            .collect();
        let told = |part: Term| known.iter().find(|(old, _)| *old == part).map(|(_, new)| *new);
        let new = asker.terms.map(whole, &mut |_, part, _| told(part));
        if new.is_local() {
            whole
        } else {
            new
        }
    }
    pub(super) fn is_sized(&self, ty: Term) -> Option<Scheme> {
        let t = self.answers();
        Some(self.as_written(self.terms.make(Kind::Trait(t.lang.sized?), &[ty])))
    }
    /// `T: Sized` for the parameters that have it: `relaxed` has a bit for each that has not.
    pub(super) fn sized_params(&self, kinds: &[ParamKind], relaxed: u64, out: &mut Vec<Scheme>) {
        for n in self.sized_numbers(kinds, relaxed) {
            out.extend(self.is_sized(self.terms.make(Kind::Param(n), &[])));
        }
    }
    pub(super) fn sized_numbers(&self, kinds: &[ParamKind], relaxed: u64) -> Vec<u32> {
        let has = |n: &u32| {
            kinds[*n as usize] == ParamKind::Type && (*n >= 64 || relaxed >> n & 1 == 0)
        };
        (0..kinds.len() as u32).filter(has).collect()
    }
    pub(super) fn trait_ready(&self, tr: TraitId) -> Trait {
        if self.traits[tr].state == BoundsAre::Unread {
            crate::decls::trait_bounds(self, tr);
        }
        self.traits[tr]
    }
    /// Which of its parameters may have no size.
    pub fn relaxed_params(&self, f: FnId) -> u64 {
        let fun = &self.fns[f];
        if f < NBF {
            return u64::MAX;
        }
        let said = match fun.of_trait() {
            Some(t) if !fun.derived() => (!fun.sized && !self.self_sized(t)) as u64,
            _ if fun.home.is_impl() => self.timpls[fun.home.expect_impl()].rlx,
            _ => 0,
        };
        if !self.has_text(f) {
            return said;
        }
        *self.answers().relaxed.get(f.bits(), || {
            let (own, around) = (&self.signature_of_fn(f).header, self.header_around(f));
            // Its clauses have those of what is around it, too.
            let (relaxed, sized) = self.relaxed_by(own);
            let around = around.map_or(0, |around| self.relaxed_by(around).0);
            (said | relaxed | around) & !sized
        })
    }
    /// What a header says of the first 64 parameters: which may lack a size, and which have one all the same.
    pub(super) fn relaxed_by(&self, header: &Header) -> (u64, u64) {
        let w = &self.terms;
        let bit = |term: Term| match w.kind(term) {
            Kind::Param(n) => 1u64.checked_shl(n).unwrap_or(0),
            _ => 0,
        };
        let (mut relaxed, mut sized) = (header.relaxed.iter().fold(0, |all, term| all | bit(*term)), 0);
        for clause in &header.clauses {
            let Kind::Trait(id) = w.kind(*clause) else { continue };
            let about = bit(w.children(*clause)[0]);
            match self.traits[TraitId::at(id.0)].lang.get() {
                Some(La::PSIZED | La::MSIZED) => relaxed |= about,
                Some(La::TSIZED) => sized |= about,
                _ => {}
            }
        }
        (relaxed, sized)
    }
    pub(super) fn relaxed_type(&self, a: AdtId) -> u64 {
        let x = &self.adts[a];
        if x.gt & !GC == 0 {
            return 0;
        }
        (0..x.np.min(64))
            .filter(|i| crate::fx::relaxed(self, a, *i))
            .map(|i| 1 << i)
            .sum()
    }
}

pub fn lifetimes_among(kinds: &[ParamKind]) -> u32 {
    kinds.iter().filter(|kind| **kind == ParamKind::Lifetime).count() as u32
}
/// Parameters of these kinds as the arguments of their item within itself: lifetimes are erased.
pub fn own_params(kinds: &[ParamKind]) -> Vec<Ty> {
    let own = |(n, kind): (u32, &ParamKind)| match kind {
        ParamKind::Lifetime => t::ERASED,
        _ => Ty::param(n),
    };
    (0..).zip(kinds).map(own).collect()
}

#[derive(Clone, Copy)]
pub enum WithParams {
    Fn(FnId),
    Adt(AdtId),
    Alias(AliasId),
    Trait(TraitId),
    Impl(WrittenId),
}
impl G {
    /// The names of all parameters but those of a fn that are `impl Trait`, for messages.
    #[cold]
    pub fn names_of_params(&self, of: WithParams) -> Vec<String> {
        let of_alias;
        let header = match of {
            WithParams::Fn(f) if !self.has_text(f) => return vec![],
            WithParams::Fn(f) => &self.signature_of_fn(f).header,
            WithParams::Adt(a) => self.head_of_type(a),
            WithParams::Alias(a) => {
                of_alias = declared::read_or_fail(declared::Reader::new(self).of_alias(a)).0;
                &of_alias
            }
            WithParams::Trait(tr) => self.header_of_trait(tr),
            WithParams::Impl(id) => self.header_of_impl(id),
        };
        let mut names = vec![];
        for (_, name, is) in &header.names {
            if let BodyDef::Param(n) | BodyDef::ConstParam(n) = is {
                names.resize((*n as usize + 1).max(names.len()), "'_".to_string());
                names[*n as usize] = Door::text(self, *name).into();
            }
        }
        let has_self = match of {
            WithParams::Trait(_) => true,
            WithParams::Fn(f) => self.fns[f].of_trait().is_some(),
            _ => false,
        };
        if has_self {
            names.resize(names.len().max(1), String::new());
            names[0] = "Self".into();
        }
        names
    }
}
