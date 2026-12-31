//! Applying a candidate: what it makes equal, and what it leads to.
use super::{fit::Fit, Asker, Pending};
use crate::{ids::*, items::*, known::*, term::*};

/// Something that may prove a goal.
#[derive(Clone, Debug)]
pub(super) struct Candidate {
    pub source: Source,
    pub how: How,
    /// It holds without any condition.
    pub is_certain: bool,
}

#[derive(Clone, Debug)]
pub(super) enum How {
    Impl(ImplId),
    /// The goal must equal this fact.
    Fact(Term),
    /// These must be equal, and these goals must hold.
    Goals {
        equal: Vec<(Term, Term)>,
        goals: Vec<Term>,
    },
}

impl Candidate {
    pub fn by_impl(id: ImplId) -> Self {
        Candidate { source: Source::Impl(id), how: How::Impl(id), is_certain: false }
    }
    pub fn by_fact(source: Source, fact: Term) -> Self {
        Candidate { source, how: How::Fact(fact), is_certain: false }
    }
    pub fn built_in(equal: Vec<(Term, Term)>, goals: Vec<Term>) -> Self {
        Candidate { source: Source::BuiltIn, how: How::Goals { equal, goals }, is_certain: false }
    }
    /// A rule of the compiler that has only these conditions.
    pub fn if_all(goals: Vec<Term>) -> Self {
        Candidate { is_certain: goals.is_empty(), ..Self::built_in(vec![], goals) }
    }
    pub fn uncertain(self) -> Self {
        Candidate { is_certain: false, ..self }
    }
}

/// Goals about lifetimes only.
pub(super) fn is_outlives(kind: Kind) -> bool {
    matches!(kind, Kind::Outlives | Kind::TypeOutlives)
}

impl<I: Items> Asker<'_, I> {
    /// A declared term with these arguments.
    pub fn instantiate(&mut self, scheme: Scheme, arguments: &[Term]) -> Term {
        const ANY: Flags = Flags::PARAM.or(Flags::NAMED);
        let term = self.form_of(scheme);
        if !self.terms.has(term, ANY) {
            return term;
        }
        self.terms.map(term, &mut |terms, t, depth| {
            if !terms.has(t, ANY) {
                return Some(t);
            }
            match terms.kind(t) {
                Kind::Param(i) | Kind::Named(i) if (i as usize) < arguments.len() => {
                    Some(terms.inwards(arguments[i as usize], depth))
                }
                // One that an opaque type captures, which nobody has asked for.
                Kind::Named(_) => Some(terms.global.erased()),
                _ => None,
            }
        })
    }
    /// A new variable for each parameter.
    pub fn fresh(&mut self, params: &[ParamKind]) -> Vec<Term> {
        let fresh = |&param: &ParamKind| match param {
            ParamKind::Lifetime => self.some_lifetime(),
            ParamKind::Type => self.variable(VarKind::Type),
            ParamKind::Const => self.variable(VarKind::Const),
        };
        params.iter().map(fresh).collect()
    }

    /// Whether the candidate can prove the goal at all, and what must hold for it.
    pub(super) fn confirm(&mut self, candidate: &Candidate, goal: Term, p: &Pending, out: &mut Vec<Pending>) -> bool {
        match &candidate.how {
            How::Impl(id) => self.confirm_impl(*id, goal, p, out).is_some(),
            How::Fact(fact) => {
                let mut fact = self.open_fact(*fact);
                if !matches!(candidate.source, Source::Env(_)) {
                    fact = self.normalize(fact, p, out);
                }
                if !self.unify_children(fact, goal) {
                    return false;
                }
                if let Source::Object(_) = candidate.source {
                    self.dyn_owes(goal, p, out);
                }
                true
            }
            How::Goals { equal, goals } => {
                for &(a, b) in equal {
                    let a = self.normalize(a, p, out);
                    let b = self.normalize(b, p, out);
                    if !self.unify(a, b) {
                        return false;
                    }
                }
                out.extend(goals.iter().map(|&goal| p.nested(goal)));
                true
            }
        }
    }

    /// Makes the head of an impl, which is normalized, the goal. An associated type that names a lifetime of a `for` in
    /// it can only be replaced once the types before it are known: `impl<T: Id> A<for<'a> fn(T::This<'a>)> for T`.
    pub fn unify_head(&mut self, head: Term, goal: Term, p: &Pending, out: &mut Vec<Pending>) -> bool {
        if !self.terms.has(head, Flags::ASSOC) {
            return self.unify_children(head, goal);
        }
        let [own, wanted] = [head, goal].map(|side| self.children_of(side));
        own.len() == wanted.len()
            && own.iter().zip(wanted.iter()).all(|(own, wanted)| {
                let own = self.resolve(*own);
                let own = self.normalize(own, p, out);
                self.unify(own, *wanted)
            })
    }
    /// The arguments with which an impl proves the goal, and what must hold for it.
    pub(super) fn confirm_impl(
        &mut self,
        id: ImplId,
        goal: Term,
        p: &Pending,
        out: &mut Vec<Pending>,
    ) -> Option<Vec<Term>> {
        let an_impl = self.items.impl_(id);
        let arguments = match self.fit_goal(an_impl, goal) {
            Fit::Args(arguments) => arguments,
            Fit::No => return None,
            Fit::Unify => {
                let arguments = self.fresh(&an_impl.params);
                let head = self.instantiate(an_impl.head, &arguments);
                let head = self.normalize(head, p, out);
                if !self.unify_head(head, goal, p, out) {
                    return None;
                }
                arguments
            }
        };
        for &clause in &an_impl.clauses {
            if self.is_plainly_sized_clause(clause, &arguments, p.env) {
                continue;
            }
            let kind = self.terms.kind(self.form_of(clause));
            let nested = self.instantiate(clause, &arguments);
            if !self.is_about_lifetimes_only(kind, nested) {
                out.push(p.nested(nested));
            }
        }
        if self.relates_lifetimes() {
            self.owe_lifetimes(goal, p, out);
        }
        Some(arguments)
    }
    /// Whether a condition may be left out because lifetimes are.
    fn is_about_lifetimes_only(&self, kind: Kind, goal: Term) -> bool {
        // The new solver waits until all variables of the type are known.
        let waits = kind == Kind::TypeOutlives && self.rules == Rules::New && self.terms.has(goal, Flags::VAR);
        !self.relates_lifetimes() && is_outlives(kind) && !waits
    }
    /// What the trait and those above it say of lifetimes is not checked with the impl for every use: each use owes it.
    fn owe_lifetimes(&mut self, goal: Term, p: &Pending, out: &mut Vec<Pending>) {
        for above in self.supertraits(goal) {
            let above = self.open_fact(above);
            let Kind::Trait(id) = self.terms.kind(above) else {
                continue;
            };
            let Some(its_trait) = self.items.trait_(id) else {
                continue;
            };
            let arguments = self.children_of(above);
            for &clause in &its_trait.supers {
                if is_outlives(self.terms.kind(clause.written)) {
                    let nested = self.instantiate(clause, &arguments);
                    out.push(p.nested(nested));
                }
            }
        }
    }
    /// A `dyn` type has the trait only if what the trait demands of its types holds for it too.
    fn dyn_owes(&mut self, goal: Term, p: &Pending, out: &mut Vec<Pending>) {
        let Kind::Trait(id) = self.terms.kind(goal) else { return };
        let Some(its_trait) = self.items.trait_(id) else { return };
        let arguments = self.children_of(goal);
        let items = its_trait.items.iter().filter_map(|&item| self.items.assoc(item));
        let types = items.filter(|item| item.is_type && item.params.len() == its_trait.params.len());
        let of_types = types.flat_map(|item| item.bounds.iter().chain(&item.inner_bounds));
        let owed: Vec<Scheme> = its_trait.supers.iter().chain(of_types).copied().collect();
        for clause in owed {
            if self.relates_lifetimes() || !is_outlives(self.terms.kind(clause.erased)) {
                let nested = self.instantiate(clause, &arguments);
                out.push(p.nested(nested));
            }
        }
    }

    /// A goal about a trait, then those about all its supertraits.
    pub fn supertraits(&mut self, goal: Term) -> Vec<Term> {
        let mut all = vec![goal];
        let mut next = 0;
        while let Some(&goal) = all.get(next) {
            next += 1;
            let goal = self.open_fact(goal);
            let Kind::Trait(id) = self.terms.kind(goal) else {
                continue;
            };
            let Some(its_trait) = self.items.trait_(id) else {
                continue;
            };
            let arguments = self.children_of(goal);
            for &clause in &its_trait.supers {
                if matches!(self.terms.kind(self.terms.inside_for(clause.erased)), Kind::Trait(_)) {
                    let above = self.instantiate(clause, &arguments);
                    if !all.contains(&above) {
                        all.push(above);
                    }
                }
            }
        }
        all
    }
}
