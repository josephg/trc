//! "Is a subtype of". Types differ from their subtypes in lifetimes only, and free ones are left out here. What remains
//! is where a type binds them: `for<'a> fn(&'a u8)` is a subtype of `fn(&'x u8)` but not the other way round. So two
//! variables of which one becomes this and the other that must not be one variable.
//!
//! - Two unbound variables wait. They never become equal by themselves, also not at the end of a body.
//! - As soon as one side is known, the other gets the same shape. Where that has unbound variables, it gets others, and
//!   these wait in the same way; but where a type may not vary they are the same.
//! - Two known types are compared part by part. Whether each `for<..>` is general enough is an answer of its own, as
//!   rustc looks at it in some places only: see `Related::NotGeneral`.
use super::{steps::Step, Asker, Pending};
use crate::{few::FewMap, items::*, term::*};

/// What comes up while two types are compared.
#[derive(Default)]
struct Relating {
    /// Pairs of unbound variables that are still to be related.
    goals: Vec<Term>,
    /// Each pair of parts is compared once.
    seen: FewMap<(Term, Term, u8), (), 4>,
    /// Which lifetimes must live at least as long as which others, where one of them is bound by a `for<..>`.
    outlives: Vec<Outlives>,
}

struct Outlives {
    longer: Term,
    shorter: Term,
}

/// What came of comparing two types that fit each other but for their lifetimes.
pub(crate) struct Compared {
    /// Goals about the pairs of unbound variables that wait now.
    pub open: Vec<Term>,
    /// Whether each `for<..>` of the subtype is as general as the one that it stands for.
    pub is_general: bool,
}

impl<'w, I: Items> Asker<'w, I> {
    pub(super) fn step_subtype(&mut self, goal: Term, p: Pending) -> Step {
        let (sub, sup) = (self.shallow(self.terms.child(goal, 0)), self.shallow(self.terms.child(goal, 1)));
        if sub != sup && self.is_type_var(sub) && self.is_type_var(sup) {
            return Step::Wait(p.waiting(goal));
        }
        match self.compare_types(sub, sup) {
            // This is no try any more: what is not general enough here is an error, at the latest in the borrow
            // checker.
            Some(Compared { open, is_general: true }) if open.is_empty() => Step::Done,
            Some(Compared { open, is_general: true }) => {
                Step::More(open.into_iter().map(|goal| p.nested(goal)).collect())
            }
            _ => Step::No,
        }
    }
    /// Makes `sub` a subtype of `sup` as far as they are known; `None` if it cannot be one.
    pub(crate) fn compare_types(&mut self, sub: Term, sup: Term) -> Option<Compared> {
        let mut relating = Relating::default();
        // The lifetimes of the binders are of no interest afterwards.
        let (levels, placeholders) = (self.for_lifetimes.levels.len(), self.for_lifetimes.placeholders);
        let fits = self.relate_in(sub, sup, Variance::Covariant, &mut relating);
        let is_general = self.are_general(&relating.outlives);
        // What a variable was bound to may name them: they stand for something outside from now on.
        self.for_lifetimes.levels[levels..].fill(0);
        self.for_lifetimes.placeholders = placeholders;
        fits.then_some(Compared { open: relating.goals, is_general })
    }

    /// `at`: how the two stand to each other. `Covariant`: `a` is the subtype.
    fn relate_in(&mut self, a: Term, b: Term, at: Variance, relating: &mut Relating) -> bool {
        let (a, b) = (self.shallow(a), self.shallow(b));
        let pair = (a, b, at as u8);
        if a == b || relating.seen.get(pair).is_some() {
            return true;
        }
        if at == Variance::Bivariant {
            // Such a type is told by a bound like `S: Iterator<Item = T>`, so both are the same in the end, and nobody
            // else says what an unbound one is.
            return self.terms.kind(a).is_lifetime() || self.unify(a, b);
        }
        if self.is_opaque_and_hidden(a, b) {
            return true;
        }
        relating.seen.insert(pair, ());
        let kinds = (self.terms.kind(a), self.terms.kind(b));
        if kinds.0.is_lifetime() && kinds.1.is_lifetime() {
            // The longer one is the subtype.
            if at != Variance::Contravariant {
                relating.outlives.push(Outlives { longer: a, shorter: b });
            }
            if at != Variance::Covariant {
                relating.outlives.push(Outlives { longer: b, shorter: a });
            }
            return true;
        }
        match kinds {
            (Kind::TypeVar(_), Kind::TypeVar(_)) => {
                let sides = match at {
                    Variance::Covariant => [a, b],
                    Variance::Contravariant => [b, a],
                    Variance::Invariant | Variance::Bivariant => return self.unify(a, b),
                };
                relating.goals.push(self.terms.make(Kind::Subtype, &sides));
                true
            }
            (Kind::TypeVar(i), _) => self.take_shape(i, a, b, at, &mut relating.goals),
            (_, Kind::TypeVar(i)) => {
                let flipped = Variance::Contravariant.within(at);
                self.take_shape(i, b, a, flipped, &mut relating.goals)
            }
            (Kind::FnPointer(header, m), Kind::FnPointer(other, n)) => {
                header == other && self.relate_binders([a, b], [m, n], at, relating)
            }
            (Kind::DynTrait(c, m), Kind::DynTrait(d, n)) => c == d && self.relate_binders([a, b], [m, n], at, relating),
            (Kind::DynAssoc(c, m), Kind::DynAssoc(d, n)) => c == d && self.relate_binders([a, b], [m, n], at, relating),
            (x, y) if x == y && x.variable().is_none() => self.relate_children(a, b, at, relating),
            _ => self.unify(a, b),
        }
    }
    fn relate_children(&mut self, a: Term, b: Term, at: Variance, relating: &mut Relating) -> bool {
        let kind = self.terms.kind(a);
        let (of_a, of_b) = (self.children_of(a), self.children_of(b));
        let variances = self.variances_of(kind);
        let len = of_a.len();
        (len == of_b.len() || matches!(kind, Kind::Opaque(_)))
            && of_a.iter().zip(of_b.iter()).enumerate().all(|(i, (&x, &y))| {
                let inner = Variance::of_child(kind, i, len, variances);
                // The parts of a `dyn` type vary by what their own `for<..>` binds.
                let inner = if kind == Kind::Dyn { Variance::Covariant } else { inner };
                self.relate_in(x, y, at.within(inner), relating)
            })
    }
    /// Two terms that bind so many lifetimes themselves. For all lifetimes of the supertype there must be some of the
    /// subtype with which it holds; where they may not vary, this must be so in both directions.
    fn relate_binders(&mut self, [a, b]: [Term; 2], [m, n]: [u16; 2], at: Variance, relating: &mut Relating) -> bool {
        if m == 0 && n == 0 {
            return self.relate_children(a, b, at, relating);
        }
        let mut holds = true;
        if at != Variance::Contravariant {
            let general = self.open_for_all(b, n);
            let some = self.open_for_some(a, m);
            holds &= self.relate_children(some, general, at, relating);
        }
        if at != Variance::Covariant {
            let general = self.open_for_all(a, m);
            let some = self.open_for_some(b, n);
            holds &= self.relate_children(general, some, at, relating);
        }
        holds
    }
    fn open_for_all(&mut self, term: Term, lifetimes: u16) -> Term {
        let all = self.new_placeholders(lifetimes.into());
        self.open_binder(term, &all)
    }
    fn open_for_some(&mut self, term: Term, lifetimes: u16) -> Term {
        let some: Vec<Term> = (0..lifetimes).map(|_| self.lifetime_variable()).collect();
        self.open_binder(term, &some)
    }
    /// A term that binds lifetimes itself, with these for them.
    fn open_binder(&mut self, term: Term, with: &[Term]) -> Term {
        if with.is_empty() {
            return term;
        }
        self.terms.map_children(term, |terms, child| terms.open(child, with))
    }
    /// Whether nothing is demanded of a placeholder, which stands for any lifetime, that only some fulfil: that it
    /// lives as long as another one, or as one from outside, about which nothing is known here.
    fn are_general(&self, outlives: &[Outlives]) -> bool {
        let placeholders = outlives.iter().filter_map(|o| match self.terms.kind(o.longer) {
            Kind::Placeholder(p) => Some((o.longer, p)),
            _ => None,
        });
        placeholders.into_iter().all(|(placeholder, p)| {
            let mut reached = vec![placeholder];
            let mut next = 0;
            while let Some(&lifetime) = reached.get(next) {
                next += 1;
                let may_be = match self.terms.kind(lifetime) {
                    Kind::Placeholder(other) => other == p,
                    // One that was made later may be chosen to suit.
                    Kind::LifetimeVar(i) => self.for_lifetimes.levels[i as usize] > p,
                    _ => false,
                };
                if !may_be {
                    return false;
                }
                for o in outlives.iter().filter(|o| o.longer == lifetime) {
                    if !reached.contains(&o.shorter) {
                        reached.push(o.shorter);
                    }
                }
            }
            true
        })
    }

    fn variances_of(&self, kind: Kind) -> &'w [Variance] {
        match kind {
            Kind::Adt(id) => self.items.variances(id),
            _ => &[],
        }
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
            // The new variables can name what this one can.
            let level = self.variables.level(i);
            self.shape_of(known, at, level, goals)
        };
        self.unify(variable, shape)
    }
    /// The same type with new variables where it may vary. `at`: how the new type stands to the old one.
    fn shape_of(&mut self, term: Term, at: Variance, level: u32, goals: &mut Vec<Term>) -> Term {
        if !self.terms.has(term, Flags::VAR) {
            return term;
        }
        let kind = self.terms.kind(term);
        if let Kind::TypeVar(_) = kind {
            if !matches!(at, Variance::Covariant | Variance::Contravariant) {
                return term;
            }
            let new = self.variable_at(VarKind::Type, level);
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
            new.push(self.shape_of(child, at.within(inner), level, goals));
        }
        self.terms.make(kind, &new)
    }
}
