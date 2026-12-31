//! What must hold for a type to make sense.
use super::{builtin::closure_parts, Asker, Pending};
use crate::{ids::EnvId, items::*, known::Rules, reads::Rows, term::*};
use rustc_hash::FxHashSet;

/// The types that were looked at already. Mostly few.
#[derive(Default)]
struct Seen {
    few: Vec<Term>,
    many: FxHashSet<Term>,
}

impl Seen {
    const FEW: usize = 33;

    /// Whether it is new.
    fn insert(&mut self, term: Term) -> bool {
        if self.few.contains(&term) {
            return false;
        }
        if self.few.len() < Self::FEW {
            self.few.push(term);
            return true;
        }
        self.many.insert(term)
    }
}

/// The bounds that the declaration of a type demands.
pub(super) fn demands<'w, I: Items>(items: &Rows<'w, I>, kind: Kind) -> &'w [Scheme] {
    let clauses = match kind {
        Kind::Adt(id) => items.adt(id).map(|a| a.clauses),
        Kind::Function(id) => items.signature(id).map(|f| &f.clauses[..]),
        Kind::Opaque(id) => items.opaque(id).map(|o| o.clauses),
        _ => None,
    };
    clauses.unwrap_or(&[])
}

impl<I: Items> Asker<'_, I> {
    /// All that must hold for the type `term` to make sense, for whoever tells which of it does not.
    pub fn demands_of_type(&mut self, term: Term, env: EnvId) -> Vec<Term> {
        let mut all = vec![];
        self.well_formed(term, &Pending::new(term, env), &mut all);
        all.into_iter().map(|pending| pending.goal).collect()
    }
    pub(super) fn well_formed(&mut self, term: Term, p: &Pending, out: &mut Vec<Pending>) {
        self.well_formed_in(term, p, out, &mut Seen::default());
    }
    fn well_formed_in(&mut self, term: Term, p: &Pending, out: &mut Vec<Pending>, seen: &mut Seen) {
        let term = self.shallow(term);
        if !seen.insert(term) {
            return;
        }
        let kind = self.terms.kind(term);
        let children = self.children_of(term);
        let may_demand = matches!(kind, Kind::TypeVar(_) | Kind::ConstVar(_) | Kind::Adt(_) | Kind::Function(_));
        if children.is_empty() && !may_demand {
            return;
        }
        let demanded = demands(&self.items, kind);
        let mut goals: Vec<Term> = demanded.iter().map(|&clause| self.instantiate(clause, &children)).collect();
        match kind {
            Kind::TypeVar(_) | Kind::ConstVar(_) => goals.push(self.terms.make(Kind::WellFormed, &[term])),
            Kind::Array | Kind::Slice | Kind::Pattern(_) => {
                goals.push(self.sized_goal(children[0]));
                if kind == Kind::Array && matches!(self.terms.kind(children[1]), Kind::Param(_)) {
                    let usize_ = self.terms.global.primitive(Primitive::Usize);
                    goals.push(self.terms.make(Kind::ConstHasType, &[children[1], usize_]))
                }
            }
            Kind::Tuple => {
                if let Some((_, first)) = children.split_last() {
                    goals.extend(first.iter().map(|&t| self.sized_goal(t)));
                }
            }
            Kind::Ref(_) => {
                // The new solver waits until all variables of the type are known.
                let waits = self.rules == Rules::New && self.terms.has(children[1], Flags::VAR);
                if self.relates_lifetimes() || waits {
                    goals.push(self.terms.make(Kind::TypeOutlives, &[children[1], children[0]]));
                }
            }
            Kind::Assoc(id) => {
                if let Some(assoc) = self.items.assoc(id) {
                    goals.push(self.trait_goal_of(term));
                    goals.extend(assoc.clauses.iter().map(|&clause| self.instantiate(clause, &children)));
                }
            }
            Kind::Closure(_) => return self.well_formed_in(closure_parts(&children).captures, p, out, seen),
            Kind::AsyncClosure(_) => return self.well_formed_in(children[children.len() - 2], p, out, seen),
            Kind::Dyn => {
                for &part in &children[1..] {
                    if let Kind::DynTrait(id, _) = self.terms.kind(part) {
                        goals.push(self.terms.make(Kind::DynCompatible(id), &[]));
                    }
                }
            }
            _ => {}
        }
        for goal in goals {
            if !self.terms.is_open(goal) {
                out.push(p.nested(goal));
            }
        }
        for &child in children.iter() {
            self.well_formed_in(child, p, out, seen);
        }
    }
}
