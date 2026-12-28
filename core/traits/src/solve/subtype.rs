//! "Is a subtype of". Types differ from their subtypes in lifetimes only, and these are left out here. What remains is
//! where a type binds them: `for<'a> fn(&'a u8)` is a subtype of `fn(&'x u8)`, and two variables of which one becomes
//! this and the other that must not be one variable.
//!
//! - Two unbound variables wait.
//! - As soon as one side is known, the other gets the same shape. Where that has unbound variables, it gets others, and
//!   these wait in the same way; but where a type may not vary they are the same.
//! - Two known types are compared part by part.
//! - Whether one `for<..>` is general enough for the other is left to the borrow checker, as rustc does. Only a direct
//!   coercion of a function pointer to another one looks at it while types are checked, which is not asked here.
use super::{steps::Step, variables::Value, Asker, Pending};
use crate::{items::*, term::*};
use rustc_hash::FxHashSet;

/// What is compared: each pair of parts once.
type Seen = FxHashSet<(Term, Term, u8)>;

impl<'w, I: Items> Asker<'w, I> {
    pub(super) fn step_subtype(&mut self, goal: Term, p: Pending) -> Step {
        let (sub, sup) = (self.shallow(self.terms.child(goal, 0)), self.shallow(self.terms.child(goal, 1)));
        if sub == sup {
            return Step::Done;
        }
        if self.is_type_var(sub) && self.is_type_var(sup) {
            return Step::Wait(p.waiting(goal));
        }
        let mut goals = vec![];
        if !self.relate_in(sub, sup, Variance::Covariant, &mut goals, &mut Seen::default()) {
            return Step::No;
        }
        if goals.is_empty() {
            return Step::Done;
        }
        Step::More(goals.into_iter().map(|goal| p.nested(goal)).collect())
    }

    /// `at`: how the two stand to each other. `Covariant`: `a` is the subtype.
    fn relate_in(&mut self, a: Term, b: Term, at: Variance, goals: &mut Vec<Term>, seen: &mut Seen) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        if a == b || at == Variance::Bivariant || !seen.insert((a, b, at as u8)) {
            return true;
        }
        let kinds = (self.terms.kind(a), self.terms.kind(b));
        if kinds.0.is_lifetime() && kinds.1.is_lifetime() {
            return true;
        }
        let flipped = Variance::Contravariant.within(at);
        match kinds {
            (Kind::TypeVar(_), Kind::TypeVar(_)) => match at {
                Variance::Covariant => goals.push(self.terms.make(Kind::Subtype, &[a, b])),
                Variance::Contravariant => goals.push(self.terms.make(Kind::Subtype, &[b, a])),
                Variance::Invariant | Variance::Bivariant => return self.unify(a, b),
            },
            (Kind::TypeVar(i), _) => return self.take_shape(i, a, b, at, goals),
            (_, Kind::TypeVar(i)) => return self.take_shape(i, b, a, flipped, goals),
            (Kind::FnPointer(header, m), Kind::FnPointer(other, n)) => {
                return header == other && self.relate_under(a, m, b, n, at, goals, seen);
            }
            (Kind::Dyn, Kind::Dyn) => return self.relate_dyn(a, b, goals, seen),
            (x, y) if x == y && x.variable().is_none() => return self.relate_children(a, b, at, goals, seen),
            _ => return self.unify(a, b),
        }
        true
    }
    fn relate_children(&mut self, a: Term, b: Term, at: Variance, goals: &mut Vec<Term>, seen: &mut Seen) -> bool {
        let kind = self.terms.kind(a);
        let (of_a, of_b) = (self.children_of(a), self.children_of(b));
        let variances = self.variances_of(kind);
        let len = of_a.len();
        len == of_b.len()
            && of_a.iter().zip(of_b.iter()).enumerate().all(|(i, (&x, &y))| {
                let inner = Variance::of_child(kind, i, len, variances);
                self.relate_in(x, y, at.within(inner), goals, seen)
            })
    }
    fn variances_of(&self, kind: Kind) -> &'w [Variance] {
        match kind {
            Kind::Adt(id) => self.items.adt(id).map_or(&[], |adt| &adt.variances),
            _ => &[],
        }
    }
    /// The same under two binders with so many lifetimes: any may stand for them.
    #[allow(clippy::too_many_arguments)]
    fn relate_under(
        &mut self,
        a: Term,
        m: u16,
        b: Term,
        n: u16,
        at: Variance,
        goals: &mut Vec<Term>,
        seen: &mut Seen,
    ) -> bool {
        let (a, b) = (self.open_binder(a, m), self.open_binder(b, n));
        a == b || self.relate_children(a, b, at, goals, seen)
    }
    /// A term that binds lifetimes itself, with some for them.
    fn open_binder(&mut self, term: Term, lifetimes: u16) -> Term {
        if lifetimes == 0 {
            return term;
        }
        let some = self.some_lifetimes(lifetimes);
        self.terms.map_children(term, |terms, child| terms.open(child, &some))
    }
    /// The traits must be the same, with the same arguments; what their `for<..>` binds may differ.
    fn relate_dyn(&mut self, a: Term, b: Term, goals: &mut Vec<Term>, seen: &mut Seen) -> bool {
        let (of_a, of_b) = (self.children_of(a), self.children_of(b));
        of_a.len() == of_b.len()
            && of_a[1..]
                .iter()
                .zip(&of_b[1..])
                .all(|(&x, &y)| match (self.terms.kind(x), self.terms.kind(y)) {
                    (Kind::DynTrait(c, m), Kind::DynTrait(d, n)) => {
                        c == d && self.relate_under(x, m, y, n, Variance::Invariant, goals, seen)
                    }
                    (Kind::DynAssoc(c, m), Kind::DynAssoc(d, n)) => {
                        c == d && self.relate_under(x, m, y, n, Variance::Invariant, goals, seen)
                    }
                    (x, y) => x == y,
                })
    }

    /// Binds a variable to the shape of a known type. `at`: how the variable stands to that type.
    fn take_shape(&mut self, i: u32, variable: Term, known: Term, at: Variance, goals: &mut Vec<Term>) -> bool {
        let known = self.resolve(known);
        let shape = if at == Variance::Invariant || !self.terms.has(known, Flags::VAR) {
            known
        } else {
            let mut others = vec![];
            self.unbound(known, &mut others);
            // A type that holds itself has no end.
            if others.contains(&i) {
                return false;
            }
            self.shape_of(known, at, goals)
        };
        self.unify(variable, shape)
    }
    /// The same type with new variables where it may vary. `at`: how the new type stands to the old one.
    fn shape_of(&mut self, term: Term, at: Variance, goals: &mut Vec<Term>) -> Term {
        if !self.terms.has(term, Flags::VAR) {
            return term;
        }
        let kind = self.terms.kind(term);
        if let Kind::TypeVar(i) = kind {
            debug_assert!(matches!(self.variables.value(i), Value::Free(_)), "the term is resolved");
            if !matches!(at, Variance::Covariant | Variance::Contravariant) {
                return term;
            }
            let new = self.variable(VarKind::Type);
            let sides = if at == Variance::Covariant {
                [new, term]
            } else {
                [term, new]
            };
            goals.push(self.terms.make(Kind::Subtype, &sides));
            return new;
        }
        if kind.variable().is_some() {
            return term;
        }
        let variances = self.variances_of(kind);
        let old = self.children_of(term);
        let mut new = Vec::with_capacity(old.len());
        for (i, &child) in old.iter().enumerate() {
            let inner = Variance::of_child(kind, i, old.len(), variances);
            new.push(self.shape_of(child, at.within(inner), goals));
        }
        self.terms.make(kind, &new)
    }
}
