//! How types depend on their arguments, worked out from their fields when somebody first asks, as in rustc's
//! `variance`. Types whose fields name each other are worked out together: each begins as if it did not depend on
//! anything, and what the fields say is added until nothing changes.
use super::*;
use rustc_hash::{FxHashMap, FxHashSet};

/// One of the types that are being worked out.
struct Open<'g> {
    id: AdtId,
    fields: &'g [Term],
    variances: Box<[Variance]>,
}

impl G {
    /// By argument. Empty for a type whose fields this thread is just reading: nobody can say it yet.
    pub(super) fn variances_of_type(&self, a: AdtId) -> &[Variance] {
        let table = &self.answers().variances;
        if let Some(found) = table.there(a.bits()) {
            return found;
        }
        let Some(open) = self.types_within(a) else {
            return &[];
        };
        for one in self.settled_variances(open) {
            table.get(one.id.bits(), || one.variances);
        }
        table.there(a.bits()).expect("it is the first of them")
    }

    /// This type and all others with arguments that its fields name, and theirs, but for those that are known.
    fn types_within(&self, a: AdtId) -> Option<Vec<Open<'_>>> {
        let answers = self.answers();
        let terms = Terms::new(&self.terms);
        let mut open = vec![self.open_type(a)?];
        let mut seen = FxHashSet::from_iter([a]);
        let mut next = 0;
        while let Some(Open { fields, .. }) = open.get(next) {
            next += 1;
            let mut named = vec![];
            for field in *fields {
                terms.visit(*field, &mut |part| {
                    if let Kind::Adt(id) = terms.kind(part) {
                        let id = AdtId::at(id.0);
                        let has_args = !terms.children(part).is_empty();
                        if has_args && answers.variances.there(id.bits()).is_none() && seen.insert(id) {
                            named.push(id)
                        }
                    }
                    true
                })
            }
            for id in named {
                open.push(self.open_type(id)?)
            }
        }
        Some(open)
    }
    fn open_type(&self, id: AdtId) -> Option<Open<'_>> {
        let adt = &self.adts[id];
        let fields = if adt.is_written() {
            &self.fields_of_type(id)?.1[..]
        } else {
            &[]
        };
        // The library says of this one what it is, whatever it is made of.
        let fields = if adt.is(La::CO_CELL) { &[] } else { fields };
        let start = if adt.is(La::PHANTOM) || adt.is(La::CO_CELL) {
            Variance::Covariant
        } else if adt.is(La::UNSAFE_CELL) || !adt.is_written() {
            Variance::Invariant
        } else {
            Variance::Bivariant
        };
        // A constant is always the very one, also if no field has it.
        let of_param = |kind: &ParamKind| match kind {
            ParamKind::Const => Variance::Invariant,
            ParamKind::Lifetime | ParamKind::Type => start,
        };
        Some(Open { id, fields, variances: self.kinds_of_type(id).iter().map(of_param).collect() })
    }

    fn settled_variances<'g>(&'g self, mut open: Vec<Open<'g>>) -> Vec<Open<'g>> {
        let places: FxHashMap<AdtId, usize> = open.iter().enumerate().map(|(n, one)| (one.id, n)).collect();
        loop {
            let mut has_changed = false;
            // What others are made of was found last.
            for n in (0..open.len()).rev() {
                let mut mine = open[n].variances.clone();
                for field in open[n].fields {
                    self.note_uses(*field, Variance::Covariant, (&open, &places), &mut mine);
                }
                has_changed |= open[n].variances != mine;
                open[n].variances = mine;
            }
            if !has_changed {
                return open;
            }
        }
    }
    fn note_uses(&self, term: Term, at: Variance, known: (&[Open], &FxHashMap<AdtId, usize>), mine: &mut [Variance]) {
        let answers = self.answers();
        let kind = self.terms.kind(term);
        let of_adt = match kind {
            Kind::Param(n) | Kind::Named(n) => {
                if let Some(mine) = mine.get_mut(n as usize) {
                    *mine = mine.and(at)
                }
                return;
            }
            Kind::Adt(id) => match known.1.get(&AdtId::at(id.0)) {
                Some(place) => &known.0[*place].variances[..],
                None => answers.variances.there(id.0).map_or(&[][..], |found| found),
            },
            _ => &[],
        };
        let children = self.terms.children(term);
        for (n, child) in children.iter().enumerate() {
            let inner = Variance::of_child(kind, n, children.len(), of_adt);
            self.note_uses(*child, at.within(inner), known, mine)
        }
    }
}
