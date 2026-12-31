//! Whether declarations are allowed, asked of core/traits. Only a clear no is an error: what the solver can't say yet
//! is accepted.
use super::*;
use derust_traits::known::Verdict;
use derust_traits::term::Flags;
use derust_traits::overlap::{inherent_overlap, overlap, Inherent, Observer, Overlap};

/// What holds within an item: its bounds, for its parameters.
pub struct Within {
    env: ids::EnvId,
}

impl Within {
    pub(super) fn env(&self) -> ids::EnvId {
        self.env
    }
}

impl G {
    /// These bounds, with all that follows from them.
    pub(super) fn env_of(&self, said: Vec<Scheme>) -> ids::EnvId {
        let Followed { all, env } = self.all_said_by(said);
        env.unwrap_or_else(|| self.answers().envs.add(&self.terms, self.with_types_resolved(all.to_vec())))
    }
    /// All that follows from these bounds. The fns of an impl mostly have the same, and each is asked for its signature
    /// and for its body.
    pub(super) fn all_said_by(&self, said: Vec<Scheme>) -> &Followed {
        let t = self.answers();
        if let Some(there) = t.followed.there(&said) {
            return there;
        }
        let all = self.elaborated(said.clone());
        let has_types = all.iter().any(|clause| self.terms.has(clause.erased, Flags::ASSOC));
        let env = (!has_types).then(|| t.envs.add(&self.terms, all.clone()));
        t.followed.get(said, || Followed { all: all.into(), env })
    }
    fn within(&self, said: Vec<Scheme>) -> Within {
        Within { env: self.env_of(said) }
    }
    /// With these bounds of today's rows, for whoever has no text.
    pub fn within_bounds(&self, bounds: &[Bound]) -> Within {
        let kinds: Box<[_]> = vec![ParamKind::Type; t::NPARAM as usize].into();
        let mut said = vec![];
        self.clauses(bounds, &kinds, &mut said);
        self.within(said)
    }
    /// Nothing is known here.
    pub fn within_nothing(&self) -> Within {
        self.within(vec![])
    }
    /// `term` with what the associated types in it are, as far as these bounds and the impls tell.
    pub fn settled_by(&self, term: Term, env: ids::EnvId) -> Term {
        let w = &self.terms;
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
    /// The same for a type in a body.
    pub fn settled_in(&self, ty: Ty, env: ids::EnvId) -> Ty {
        let settled = self.settled_by(ty.term(), env);
        crate::door::erased::Eraser::new(self).of(settled, &mut |ty| ty).unwrap_or(ty)
    }
    /// An associated type in `ty`, as far as these bounds and the impls tell what it is.
    pub fn settled_within(&self, ty: Ty, within: &Within) -> Ty {
        self.settled_in(ty, within.env)
    }
    pub fn within_type(&self, a: AdtId) -> Within {
        let header = self.head_of_type(a);
        let mut said = self.schemes(&header.clauses);
        self.sized_params(&header.kinds, self.relaxed_type(a), &mut said);
        self.within(said)
    }
    /// What an impl that is derived takes for granted: beside what the type does, that all types among its parameters have
    /// the trait, too.
    pub fn within_derive(&self, a: AdtId, tr: TraitId) -> Within {
        let kinds = self.kinds_of_type(a);
        let mut said = self.demands_of_derive(a, tr);
        self.sized_params(&kinds, self.relaxed_type(a), &mut said);
        self.within(said)
    }
    pub fn within_impl(&self, i: TImplId) -> Within {
        self.within(self.said_by_impl(i).2)
    }
    pub fn within_fn(&self, f: FnId) -> Within {
        let mut said = self.demands_of_fn(f);
        self.sized_params(&self.signature_of_fn(f).header.kinds, self.relaxed_params(f), &mut said);
        self.within(said)
    }
    /// Is it sure that `ty` is `Copy`?
    pub fn is_copy_in(&self, ty: Ty, env: ids::EnvId) -> bool {
        let w = &self.terms;
        let goal = w.make(Kind::Trait(ids::TraitId(COPY.bits())), &self.trait_args(COPY, &ty));
        Asker::new(self, Rules::Old, Mode::Check).try_all(vec![Pending::new(goal, env)]).verdict == Verdict::Yes
    }
    /// Is it sure that this does not hold?
    pub fn is_refused(&self, within: &Within, bound: Bound) -> bool {
        let mut asker = Asker::new(self, Rules::Old, Mode::Check);
        asker.try_all(vec![Pending::new(bound.clause().term(), within.env)]).verdict == Verdict::No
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
        let [a, b] = [a, b].map(|id| si::Items::impl_(self, ids::ImplId(id.bits())));
        let head = self.terms.children(a.head.erased);
        let mut said = a.clauses.clone();
        if let Kind::Trait(_) = self.terms.kind(a.head.erased) {
            said.push(same(a.head.erased))
        }
        let env = self.env_of(said);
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
