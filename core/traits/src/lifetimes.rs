//! What an answer says about lifetimes. `Asker::rules_of` works it out.
use crate::{
    solve::{Relation, RelationKind},
    term::*,
    terms::Terms,
};
use rustc_hash::{FxHashMap, FxHashSet};

/// A side of a relation between lifetimes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Side {
    /// The n-th lifetime of the question, counted by place, then of the value.
    At(u16),
    Static,
    /// See `Kind::Named`.
    Named(u32),
    /// A parameter or an associated or opaque type as a whole.
    Type(Term),
}

impl Side {
    /// What a term is by itself, wherever it stands.
    pub fn of(terms: &Terms, term: Term) -> Option<Side> {
        match terms.kind(term) {
            Kind::Static => Some(Side::Static),
            Kind::Named(i) => Some(Side::Named(i)),
            Kind::Param(_) | Kind::Assoc(_) | Kind::Opaque(_) if !term.is_local() => Some(Side::Type(term)),
            _ => None,
        }
    }
}

/// The first lives at least as long as the second.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Rule(pub Side, pub Side);

impl Rule {
    /// The types that it names.
    pub fn each_term(&self, f: &mut impl FnMut(Term)) {
        for side in [self.0, self.1] {
            if let Side::Type(term) = side {
                f(term);
            }
        }
    }
}

/// Everything that follows between the sides that `sides` names, from relations over any lifetimes.
pub fn rules_from(relations: &[Relation], sides: impl Fn(Term) -> Vec<Side>) -> Box<[Rule]> {
    let mut shorter: FxHashMap<Term, Vec<Term>> = FxHashMap::default();
    let mut nodes: FxHashSet<Term> = FxHashSet::default();
    for &Relation { kind, sides: [a, b] } in relations {
        nodes.extend([a, b]);
        shorter.entry(a).or_default().push(b);
        if kind == RelationKind::Equal {
            shorter.entry(b).or_default().push(a);
        }
    }
    let mut rules = FxHashSet::default();
    for &node in &nodes {
        let from = sides(node);
        if from.is_empty() {
            continue;
        }
        let mut todo = vec![node];
        let mut done = FxHashSet::default();
        while let Some(next) = todo.pop() {
            if !done.insert(next) {
                continue;
            }
            for side in sides(next) {
                // What outlives 'static outlives all.
                if side == Side::Static {
                    todo.extend(&nodes);
                }
                let new = from.iter().filter(|&&f| f != side && f != Side::Static);
                rules.extend(new.map(|&f| Rule(f, side)));
            }
            todo.extend(shorter.get(&next).into_iter().flatten());
        }
    }
    let mut rules: Vec<Rule> = rules.into_iter().collect();
    rules.sort();
    rules.into()
}
