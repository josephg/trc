//! What an answer says about lifetimes. `Asker::rules_of` works it out.
use crate::{
    ordered::Ordered,
    solve::{Relation, RelationKind},
    tables::Held,
    term::*,
    terms::Terms,
};
use derust_holding::holds;
use rustc_hash::{FxHashMap, FxHashSet};

/// A side of a relation between lifetimes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Side {
    /// The n-th lifetime of the question, counted by place, then of the value.
    At(u32),
    Static,
    /// See `Kind::Named`.
    Named(u32),
    /// A parameter or an associated or opaque type as a whole.
    Type(Term),
}
holds! { impl<T: From<Held>> Holds<T> for enum Side { At(place), Static, Named(number), Type(term) } }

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
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub struct Rule(pub Side, pub Side);
holds! { impl<T: From<Held>> Holds<T> for struct Rule(longer, shorter) }

/// Everything that follows between the sides that `sides` names, from relations over any lifetimes. In the order in
/// which it is found, as numbers of terms differ from run to run.
pub fn rules_from(relations: &[Relation], sides: impl Fn(Term) -> Vec<Side>) -> Box<[Rule]> {
    let mut shorter: FxHashMap<Term, Vec<Term>> = FxHashMap::default();
    let mut nodes = Ordered::default();
    for &Relation { kind, sides: [a, b] } in relations {
        nodes.add(a);
        nodes.add(b);
        shorter.entry(a).or_default().push(b);
        if kind == RelationKind::Equal {
            shorter.entry(b).or_default().push(a);
        }
    }
    let mut rules = Ordered::default();
    for &node in &nodes.list {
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
                    todo.extend(&nodes.list);
                }
                for &longer in from.iter().filter(|&&f| f != side && f != Side::Static) {
                    rules.add(Rule(longer, side));
                }
            }
            todo.extend(shorter.get(&next).into_iter().flatten());
        }
    }
    rules.list.into()
}
