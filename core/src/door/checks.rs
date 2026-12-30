//! Whether declarations are allowed, asked of core/traits. Only a clear no is an error: what the solver can't say yet
//! is accepted.
use super::*;
use derust_traits::known::Verdict;
use derust_traits::term::Flags;
use derust_traits::overlap::{inherent_overlap, overlap, Inherent, Observer, Overlap};

/// What holds within an item: its bounds, for its parameters.
pub struct Within {
    env: ids::EnvId,
    kinds: Box<[ParamKind]>,
}

impl Within {
    pub(super) fn env(&self) -> ids::EnvId {
        self.env
    }
}

impl G {
    /// These bounds, with all that follows from them.
    pub(super) fn env_of(&self, said: Vec<Scheme>) -> ids::EnvId {
        let t = self.answers();
        t.envs.add(&t.terms, self.with_types_resolved(self.elaborated(said)))
    }
    fn within(&self, said: Vec<Scheme>, kinds: Box<[ParamKind]>) -> Within {
        Within { env: self.env_of(said), kinds }
    }
    /// With these bounds of today's rows, for whoever has no text.
    pub fn within_bounds(&self, bounds: &[Bound]) -> Within {
        let kinds: Box<[_]> = vec![ParamKind::Type; t::params() as usize].into();
        let mut said = vec![];
        self.clauses(bounds, &kinds, &mut said);
        self.within(said, kinds)
    }
    /// Nothing is known here.
    pub fn within_nothing(&self) -> Within {
        self.within(vec![], Box::default())
    }
    /// `term` with what the associated types in it are, as far as these bounds and the impls tell.
    pub fn settled_by(&self, term: Term, env: ids::EnvId) -> Term {
        let w = &self.answers().terms;
        if term.is_local() || !w.has(term, Flags::ASSOC) || w.has(term, Flags::SLOT) {
            return term;
        }
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let mut open = vec![];
        let settled = asker.normalize(term, &Pending::new(term, env), &mut open);
        let settled = asker.resolve(settled);
        if open.is_empty() && !settled.is_local() {
            settled
        } else {
            term
        }
    }
    /// A fn pointer or object of today's types with these in the place of its parameters, by way of the terms, which know where
    /// each lifetime stands.
    pub fn pointer_for(&self, ty: Ty, args: &[Ty]) -> Ty {
        let term = self.term(ty);
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let term = asker.instantiate(same(term), &self.terms_of(args));
        let settled = self.settled_by(term, Envs::EMPTY);
        let made = types::Types::new(self, &[]).of(settled, &mut |ty| ty);
        made.unwrap_or_else(|_| unreachable!("a pointer made of a row is one"))
    }
    /// The same for one of today's types, in a body with these parameters.
    pub fn settled_in(&self, ty: Ty, kinds: &[ParamKind], env: ids::EnvId) -> Ty {
        let settled = self.settled_by(self.numbered(self.term(ty), kinds), env);
        types::Types::new(self, kinds).of(settled, &mut |ty| ty).unwrap_or(ty)
    }
    /// An associated type in `ty`, as far as these bounds and the impls tell what it is.
    pub fn settled_within(&self, ty: Ty, within: &Within) -> Ty {
        self.settled_in(ty, &within.kinds, within.env)
    }
    pub fn within_type(&self, a: AdtId) -> Within {
        let header = self.head_of_type(a);
        let mut said = self.schemes(&header.clauses);
        self.sized_params(&header.kinds, self.relaxed_type(a), &mut said);
        self.within(said, header.kinds.clone().into())
    }
    /// What an impl that is derived takes for granted: beside what the type does, that all types among its parameters have
    /// the trait, too.
    pub fn within_derive(&self, a: AdtId, tr: TraitId) -> Within {
        let kinds = self.kinds_of_type(a);
        let mut said = self.demands_of_derive(a, tr);
        self.sized_params(&kinds, self.relaxed_type(a), &mut said);
        self.within(said, kinds)
    }
    pub fn within_impl(&self, i: TImplId) -> Within {
        let (kinds, _, said) = self.said_by_impl(i);
        self.within(said, kinds)
    }
    pub fn within_fn(&self, f: FnId) -> Within {
        let kinds = Door::func(self, ids::FnId(f.bits())).generics.kinds.clone();
        let mut said = self.demands_of_fn(f, &kinds);
        self.sized_params(&kinds, self.relaxed_params(f), &mut said);
        self.within(said, kinds)
    }
    /// Is it sure that `ty`, for the parameters `kinds`, is `Copy`?
    pub fn is_copy_in(&self, ty: Ty, kinds: &[ParamKind], env: ids::EnvId) -> bool {
        let w = &self.answers().terms;
        let goal = w.make(Kind::Trait(ids::TraitId(COPY.bits())), &self.trait_args(COPY, &ty));
        let goal = self.numbered(goal, kinds);
        Asker::new(self, Rules::Old, Mode::Check).try_all(vec![Pending::new(goal, env)]).verdict == Verdict::Yes
    }
    /// Is it sure that `args` has the trait not?
    pub fn is_refused(&self, within: &Within, tr: TraitId, args: Ty) -> bool {
        let w = &self.answers().terms;
        let goal = w.make(Kind::Trait(ids::TraitId(tr.bits())), &self.trait_args(tr, &args));
        let goal = self.numbered(goal, &within.kinds);
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        asker.try_all(vec![Pending::new(goal, within.env)]).verdict == Verdict::No
    }
    fn observer(&self) -> Observer<'_> {
        Observer { here: numbers::crate_number(true), sees: Some(&self.answers().sees), negative_counts: false }
    }
    /// Items with one name in impls without a trait that may be for the same type.
    pub(super) fn wrong_names(&self) -> Vec<CompileError> {
        let pairs = std::mem::take(&mut *self.same_names.lock().unwrap());
        let mut found = vec![];
        for (a, b) in pairs {
            let of = |x: Def| match dk(x) {
                d::FN => {
                    let f = &self.fns[FnId::of(x)];
                    Some((f.imp.get()?, f.name, f.sig))
                }
                d::CONST => {
                    let c = &self.consts[ConstId::of(x)];
                    Some((c.imp.get()?, c.name, c.tok))
                }
                _ => None,
            };
            let (Some(a), Some(b)) = (of(a), of(b)) else { continue };
            let at = crate::overlaps::which(self, a.2, b.2);
            let other = if at == a.2 - 1 { b.2 } else { a.2 } - 1;
            let is_apart = || {
                let [Some(a), Some(b)] = [a.0, b.0].map(|id| self.inherent_impl(id)) else {
                    return true;
                };
                inherent_overlap(self, self.observer(), &a, &b) != Overlap::May
            };
            if a.0 != b.0 && !is_apart() && !crate::overlaps::is_other(self, at, other) {
                found.push((self.order(at), crate::overlaps::duplicate(self, a.1, at, other)))
            }
        }
        found.sort_by_key(|error| error.0);
        found.into_iter().map(|error| error.1).collect()
    }
    fn inherent_impl(&self, id: crate::keys::WrittenId) -> Option<Inherent> {
        let header = self.header_of_impl(id);
        let mut clauses = self.schemes(&header.clauses);
        self.sized_by_header(header, &mut clauses);
        Some(Inherent { params: header.kinds.clone().into(), me: self.as_written(header.me?), clauses })
    }
    /// May two impls of one trait be for the same type?
    pub fn may_overlap(&self, a: TImplId, b: TImplId) -> bool {
        let observer = Observer { negative_counts: self.feature("with_negative_coherence"), ..self.observer() };
        let [a, b] = [a, b].map(|id| ids::ImplId(id.bits()));
        overlap(self, observer, a, b, None) == Overlap::May
    }
    /// Is impl `b` for all types that impl `a` is for? Then `a` specializes it, unless that holds the other way, too.
    pub fn is_within_impl(&self, a: TImplId, b: TImplId) -> bool {
        let t = self.answers();
        let [a, b] = [a, b].map(|id| si::Items::impl_(self, ids::ImplId(id.bits())));
        let head = t.terms.children(a.head.erased);
        let mut said = a.clauses.clone();
        if let Kind::Trait(_) = t.terms.kind(a.head.erased) {
            said.push(same(a.head.erased))
        }
        let env = t.envs.add(&t.terms, self.with_types_resolved(self.elaborated(said)));
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        let arguments = asker.fresh(&b.params);
        let wider = asker.instantiate(b.head, &arguments);
        let wider = asker.terms.children(wider).to_vec();
        if wider.len() != head.len() || !wider.iter().zip(head).all(|(wider, own)| asker.unify(*wider, *own)) {
            return false;
        }
        let goals = b.clauses.iter().map(|clause| Pending::new(asker.instantiate(*clause, &arguments), env));
        let goals = goals.collect::<Vec<_>>();
        asker.try_all(goals).verdict == Verdict::Yes
    }
}
