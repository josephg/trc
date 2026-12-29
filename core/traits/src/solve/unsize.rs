//! `A: Unsize<B>`: whether a pointer to an `A` can become one to a `B`.
use super::{confirm::Candidate, select::BuiltIn, Asker, Gap};
use crate::{heads::main_trait, ids::*, items::*, term::*};

fn if_equal(equal: Vec<(Term, Term)>) -> BuiltIn {
    BuiltIn::Candidates(vec![Candidate::built_in(equal, vec![])])
}
fn never() -> BuiltIn {
    BuiltIn::Candidates(vec![])
}

impl<I: Items> Asker<'_, I> {
    pub(super) fn unsize(&mut self, id: TraitId, from: Term, to: Term) -> BuiltIn {
        let kinds = (self.terms.kind(from), self.terms.kind(to));
        match kinds {
            (_, Kind::TypeVar(_)) => BuiltIn::Unknown,
            (Kind::Dyn, Kind::Dyn) => self.unsize_dyn(from, to),
            (_, Kind::Dyn) => self.unsize_to_dyn(from, to),
            (Kind::TypeVar(_), _) => BuiltIn::Unknown,
            (Kind::Array, Kind::Slice) => if_equal(vec![(self.terms.child(from, 0), self.terms.child(to, 0))]),
            (Kind::Adt(a), Kind::Adt(b)) if a == b => self.unsize_struct(id, a, from, to),
            _ => never(),
        }
    }

    /// A part of a `dyn` type as a statement about `me`.
    pub(super) fn dyn_fact(&mut self, part: Term, me: Term) -> Term {
        let children = self.children_of(part);
        let with_me = |others: &[Term]| [&[me], others].concat();
        let (goal, lifetimes) = match self.terms.kind(part) {
            Kind::DynAuto(id) => (self.terms.make(Kind::Trait(id), &[me]), 0),
            Kind::DynTrait(id, lifetimes) => (self.terms.make(Kind::Trait(id), &with_me(&children)), lifetimes),
            Kind::DynAssoc(id, lifetimes) => {
                let (&value, arguments) = children.split_last().expect("a value");
                let assoc_type = self.terms.make(Kind::Assoc(id), &with_me(arguments));
                (self.terms.make(Kind::Equal, &[assoc_type, value]), lifetimes)
            }
            kind => unreachable!("{kind:?} in a `dyn` type"),
        };
        if lifetimes > 0 {
            self.terms.make(Kind::ForAll(lifetimes), &[goal])
        } else {
            goal
        }
    }

    fn unsize_to_dyn(&mut self, from: Term, to: Term) -> BuiltIn {
        let all = self.children_of(to);
        let (&lifetime, parts) = all.split_first().expect("the lifetime of a `dyn` type");
        let is_incompatible = |&part: &Term| match self.terms.kind(part) {
            Kind::DynTrait(id, _) => !self.items.trait_(id).is_some_and(|t| t.is_dyn_compatible),
            _ => false,
        };
        if parts.iter().any(is_incompatible) {
            return never();
        }
        let mut goals: Vec<Term> = parts.iter().map(|&part| self.dyn_fact(part, from)).collect();
        goals.push(self.sized_goal(from));
        goals.push(self.terms.make(Kind::TypeOutlives, &[from, lifetime]));
        BuiltIn::Candidates(vec![Candidate::built_in(vec![], goals)])
    }

    /// From one `dyn` type to another: fewer auto traits, or a supertrait.
    fn unsize_dyn(&mut self, from: Term, to: Term) -> BuiltIn {
        let (from_parts, to_parts) = (self.children_of(from), self.children_of(to));
        let is_auto = |terms: &crate::terms::Terms, part: Term| matches!(terms.kind(part), Kind::DynAuto(_));
        let (main_from, main_to) = (main_trait(&self.terms, from), main_trait(&self.terms, to));

        let auto_trait = |&part: &Term| match self.terms.kind(part) {
            Kind::DynAuto(id) => Some(id),
            _ => None,
        };
        let mut autos: Vec<TraitId> = from_parts[1..].iter().filter_map(auto_trait).collect();
        let wanted: Vec<TraitId> = to_parts[1..].iter().filter_map(auto_trait).collect();
        let mut above = vec![];
        if let Some((_, part)) = main_from {
            let fact = self.dyn_fact(part, from);
            above = self.supertraits(self.terms.inside_for(fact));
            for &fact in &above {
                if let Kind::Trait(id) = self.terms.kind(fact) {
                    if self.items.trait_(id).is_some_and(|t| t.is_auto) {
                        autos.push(id);
                    }
                }
            }
        }
        if wanted.iter().any(|id| !autos.contains(id)) {
            return never();
        }
        let Some((id_to, part_to)) = main_to else {
            return if_equal(vec![]);
        };
        if main_from.map(|(id, _)| id) == Some(id_to) {
            // The same type with the auto traits of the other.
            let mut parts = vec![to_parts[0]];
            parts.extend(from_parts[1..].iter().filter(|&&part| !is_auto(&self.terms, part)));
            parts.extend(to_parts[1..].iter().filter(|&&part| is_auto(&self.terms, part)));
            return if_equal(vec![(self.terms.make(Kind::Dyn, &parts), to)]);
        }
        let mut found = vec![];
        for fact in above.into_iter().skip(1) {
            if self.terms.kind(fact) != Kind::Trait(id_to) {
                continue;
            }
            let (have, want) = (&self.terms.children(fact)[1..], self.terms.children(part_to));
            if want.iter().any(|&t| self.terms.is_open(t)) {
                self.gap(Gap::UpcastUnderFor);
                continue;
            }
            let mut equal: Vec<(Term, Term)> = have.iter().copied().zip(want.iter().copied()).collect();
            // Each value of an associated type that is wanted must be there, written or by a trait above.
            let mut asked = vec![];
            for &part in &to_parts[1..] {
                let Kind::DynAssoc(id, _) = self.terms.kind(part) else {
                    continue;
                };
                let is_same = |&&own: &&Term| matches!(self.terms.kind(own), Kind::DynAssoc(other, _) if other == id);
                match from_parts[1..].iter().find(is_same) {
                    Some(&own) => equal.push((own, part)),
                    None => asked.push(self.dyn_fact(part, from)),
                }
            }
            found.push(Candidate::built_in(equal, asked));
        }
        BuiltIn::Candidates(found)
    }

    /// A struct loses its size through its last field, if nothing else names the parameters that change.
    fn unsize_struct(&mut self, id: TraitId, adt_id: AdtId, from: Term, to: Term) -> BuiltIn {
        let Some(adt) = self.items.adt(adt_id) else {
            return never();
        };
        let Some(inside) = self.items.inside(adt_id).filter(|_| adt.is_struct) else {
            return never();
        };
        let Some(last) = inside.last else {
            return never();
        };
        let mut may_change = self.parameters_of(last.erased);
        for field in inside.fields.iter().filter(|f| f.written != last.written) {
            let used = self.parameters_of(field.erased);
            may_change.retain(|i| !used.contains(i));
        }
        if may_change.is_empty() {
            return never();
        }
        let (old, new) = (self.children_of(from), self.children_of(to));
        let arguments: Vec<Term> = (0..old.len())
            .map(|i| if may_change.contains(&i) { new[i] } else { old[i] })
            .collect();
        let changed = self.terms.make(Kind::Adt(adt_id), &arguments);
        let (last_old, last_new) = (self.instantiate(last, &old), self.instantiate(last, &new));
        let goal = self.terms.make(Kind::Trait(id), &[last_old, last_new]);
        BuiltIn::Candidates(vec![Candidate::built_in(vec![(changed, to)], vec![goal])])
    }
    fn parameters_of(&self, term: Term) -> Vec<usize> {
        let mut all = vec![];
        self.terms.visit(term, &mut |t| {
            if let Kind::Param(i) = self.terms.kind(t) {
                all.push(i as usize);
            }
            true
        });
        all
    }
}
