//! Lifetimes under `for<..>`, whose own are constants for a while: placeholders.
use super::{Asker, Replaced};
use crate::{items::*, known::Mode, term::*, terms::Terms};
use rustc_hash::FxHashMap;

#[derive(Default)]
pub(super) struct ForLifetimes {
    /// What must hold between lifetimes, as far as it was noted.
    pub relations: Vec<Relation>,
    /// For each lifetime variable, how many placeholders there were when it was made: it may name only these.
    pub levels: Vec<u32>,
    /// How many placeholders there are.
    pub placeholders: u32,
}

/// What must hold between two lifetimes; for a type or parameter as a whole, between all in it and a lifetime.
#[derive(Clone, Copy, Debug)]
pub struct Relation {
    pub kind: RelationKind,
    pub sides: [Term; 2],
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RelationKind {
    Equal,
    /// Equal because of a nested goal, which says nothing against the goal itself.
    EqualBelow,
    /// The first lives at least as long as the second.
    Outlives,
}

impl Relation {
    pub fn equal(a: Term, b: Term) -> Self {
        Relation { kind: RelationKind::Equal, sides: [a, b] }
    }
    pub fn outlives(longer: Term, shorter: Term) -> Self {
        Relation { kind: RelationKind::Outlives, sides: [longer, shorter] }
    }
}

impl ForLifetimes {
    pub fn clear(&mut self) {
        self.relations.clear();
        self.levels.clear();
        self.placeholders = 0;
    }
    /// Whether it is a placeholder or lifetime variable out of reach for a variable that was made at this level.
    pub fn is_later(&self, terms: &Terms, lifetime: Term, level: u32) -> bool {
        match terms.kind(lifetime) {
            Kind::Placeholder(p) => p >= level,
            Kind::LifetimeVar(i) => self.levels[i as usize] > level,
            _ => false,
        }
    }
}

/// Lifetimes that equal each other, as trees: each leads to another one of its group or is the root.
#[derive(Default)]
struct Groups(Replaced);

impl Groups {
    fn root(&self, mut lifetime: Term) -> Term {
        while let Some(up) = self.0.get(lifetime) {
            lifetime = up;
        }
        lifetime
    }
    fn put_under(&mut self, root: Term, new_root: Term) {
        self.0.insert(root, new_root);
    }
}

fn is_free_lifetime(kind: Kind) -> bool {
    kind.is_lifetime() && !matches!(kind, Kind::Bound(..))
}

/// Adds the free lifetimes of a term, by place.
pub(super) fn free_lifetimes(terms: &Terms, term: Term, all: &mut Vec<Term>) {
    const ANY: Flags = Flags::LIFETIME.or(Flags::PLACEHOLDER);
    terms.visit_each(term, &mut |t| {
        if is_free_lifetime(terms.kind(t)) {
            all.push(t);
        }
        terms.has(t, ANY)
    });
}

impl<I: Items> Asker<'_, I> {
    pub fn lifetime_variable(&mut self) -> Term {
        let i = self.for_lifetimes.levels.len() as u32;
        self.for_lifetimes.levels.push(self.for_lifetimes.placeholders);
        self.terms.make(Kind::LifetimeVar(i), &[])
    }
    /// What stands for a lifetime that is not known yet.
    pub(super) fn some_lifetime(&mut self) -> Term {
        if self.relates_lifetimes() {
            self.lifetime_variable()
        } else {
            self.terms.global.erased()
        }
    }
    pub(super) fn some_lifetimes(&mut self, n: u16) -> Vec<Term> {
        (0..n).map(|_| self.some_lifetime()).collect()
    }
    pub(super) fn new_placeholders(&mut self, n: usize) -> Vec<Term> {
        let first = self.for_lifetimes.placeholders;
        self.for_lifetimes.placeholders += n as u32;
        (0..n as u32)
            .map(|i| self.terms.make(Kind::Placeholder(first + i), &[]))
            .collect()
    }
    /// The inside of a `for<..>`, with some lifetimes for its own: how a fact is used.
    pub(super) fn open_fact(&mut self, fact: Term) -> Term {
        match self.terms.kind(fact) {
            Kind::ForAll(n) => {
                let some = self.some_lifetimes(n);
                let inside = self.terms.child(fact, 0);
                self.terms.open(inside, &some)
            }
            _ => fact,
        }
    }

    /// The term for a variable that cannot name placeholders from `level` on: each gets a lifetime of its own, and
    /// whether the two may be equal is for `leaks` to say.
    pub(super) fn without_later(&mut self, term: Term, level: u32) -> Term {
        let relates = self.relates_lifetimes();
        let lifetimes = &mut self.for_lifetimes;
        self.terms.map(term, &mut |terms, t, _| {
            if !terms.has(t, Flags::PLACEHOLDER.or(Flags::LIFETIME_VAR)) {
                return Some(t);
            }
            if !lifetimes.is_later(terms, t, level) {
                return None;
            }
            if !relates {
                return Some(terms.global.erased());
            }
            let new = terms.make(Kind::LifetimeVar(lifetimes.levels.len() as u32), &[]);
            lifetimes.levels.push(level);
            lifetimes.relations.push(Relation::equal(new, t));
            Some(new)
        })
    }

    /// Whether the relations since `from` make a lifetime of the goal's own `for` equal to anything outside of it.
    /// Asked only of what the goal itself matched, and in the old solver of the associated types that this leads to:
    /// what nested goals and written `'a: 'b` demand is left to the borrow checker.
    pub(super) fn leaks(&self, from: usize, floor: Option<u32>) -> bool {
        let Some(floor) = floor else { return false };
        let relations = &self.for_lifetimes.relations;
        if self.is_replaying() || relations.len() == from {
            return false;
        }
        // When code is made, the lifetimes in the type of a closure or fn are erased, also those that each call chooses:
        // that they fit has been checked in the body that has it.
        let is_told = |r: &&Relation| {
            self.mode != Mode::Code || !r.sides.iter().any(|side| self.terms.kind(*side) == Kind::Erased)
        };
        let equal = || relations.iter().filter(|r| r.kind == RelationKind::Equal).filter(is_told);
        let mut groups = Groups::default();
        for relation in equal() {
            let [a, b] = relation.sides.map(|side| groups.root(side));
            if a != b {
                groups.put_under(a, b);
            }
        }
        let level = |t: Term| match self.terms.kind(t) {
            Kind::LifetimeVar(i) => self.for_lifetimes.levels[i as usize],
            Kind::Placeholder(p) => p + 1,
            _ => 0,
        };
        let mut lowest: FxHashMap<Term, u32> = FxHashMap::default();
        let mut own: FxHashMap<Term, Term> = FxHashMap::default();
        for side in equal().flat_map(|r| r.sides) {
            let root = groups.root(side);
            let its_level = level(side);
            lowest
                .entry(root)
                .and_modify(|low| *low = its_level.min(*low))
                .or_insert(its_level);
            if matches!(self.terms.kind(side), Kind::Placeholder(p) if p >= floor) {
                let other = own.insert(root, side);
                if other.is_some_and(|other| other != side) {
                    return true;
                }
            }
        }
        own.iter().any(|(root, &placeholder)| lowest[root] < level(placeholder))
    }

    /// Lifetime variables that are known to equal a placeholder become that; those that name something outside are
    /// erased.
    pub(super) fn zonk(&mut self, term: Term) -> Term {
        let concerns = if self.relates_lifetimes() {
            Flags::LIFETIME
        } else {
            Flags::LIFETIME_VAR.or(Flags::NAMED)
        };
        if self.is_replaying() || !self.terms.has(term, concerns) {
            return term;
        }
        let lifetimes = &self.for_lifetimes;
        let rank = |terms: &Terms, t: Term| match terms.kind(t) {
            Kind::Placeholder(_) => 2,
            Kind::LifetimeVar(i) if lifetimes.levels[i as usize] > 0 => 1,
            _ => 3,
        };
        let mut groups = Groups::default();
        for relation in lifetimes.relations.iter().filter(|r| r.kind != RelationKind::Outlives) {
            let [a, b] = relation.sides.map(|side| groups.root(side));
            if a == b {
                continue;
            }
            if rank(&self.terms, a) >= rank(&self.terms, b) {
                groups.put_under(b, a);
            } else {
                groups.put_under(a, b);
            }
        }
        self.terms.map(term, &mut |terms, t, _| {
            if !terms.has(t, Flags::LIFETIME) {
                return Some(t);
            }
            match terms.kind(t) {
                Kind::Named(_) | Kind::Static => Some(terms.global.erased()),
                Kind::LifetimeVar(_) => {
                    let root = groups.root(t);
                    let is_from_outside = rank(terms, root) == 3;
                    Some(if is_from_outside { terms.global.erased() } else { root })
                }
                _ => None,
            }
        })
    }

    /// With a variable for every lifetime that was left out.
    pub(super) fn with_lifetime_variables(&mut self, term: Term) -> Term {
        self.with_lifetime_variables_at(term, self.for_lifetimes.placeholders)
    }
    pub(super) fn with_lifetime_variables_at(&mut self, term: Term, level: u32) -> Term {
        let levels = &mut self.for_lifetimes.levels;
        self.terms.map_each(term, &mut |terms, t| {
            if !terms.has(t, Flags::LIFETIME) {
                return Some(t);
            }
            if terms.kind(t) != Kind::Erased {
                return None;
            }
            levels.push(level);
            Some(terms.make(Kind::LifetimeVar(levels.len() as u32 - 1), &[]))
        })
    }

    pub(crate) fn lifetime_variables(&self) -> usize {
        self.for_lifetimes.levels.len()
    }
    /// After a try whose nested goals are not kept: no placeholder is left, so the lifetime variables made since stand
    /// for something outside of the next one.
    pub(crate) fn end_of_try(&mut self, lifetime_variables: usize) {
        self.for_lifetimes.placeholders = 0;
        self.for_lifetimes.relations.clear();
        self.for_lifetimes.levels[lifetime_variables..].fill(0);
    }
}
