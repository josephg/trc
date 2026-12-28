//! How the types of the world depend on their arguments. The files do not say it, so it is worked out from the fields,
//! as rustc does.
use crate::{by_item::ByItem, World};
use derust_traits::{
    ids::{AdtId, Item},
    items::{Adt, ParamKind, Variance},
    term::*,
};

/// What two uses come to.
pub fn both(a: Variance, b: Variance) -> Variance {
    match (a, b) {
        (Variance::Bivariant, _) => b,
        (_, Variance::Bivariant) => a,
        _ if a == b => a,
        _ => Variance::Invariant,
    }
}

impl World {
    /// To be called when all files are read.
    pub fn work_out_variances(&mut self) {
        let mut found: ByItem<AdtId, Box<[Variance]>> = ByItem::default();
        for (id, adt) in self.adts.iter() {
            found.insert(id, self.variances_by_decree(id, adt));
        }
        loop {
            let mut has_changed = false;
            for (id, adt) in self.adts.iter() {
                let mut mine = found.get(id).expect("entered above").clone();
                for field in &adt.fields {
                    self.note_uses(field.written, Variance::Covariant, &found, &mut mine);
                }
                let old = found.get_or_insert_with(id, Default::default);
                has_changed |= *old != mine;
                *old = mine;
            }
            if !has_changed {
                break;
            }
        }
        for (id, adt) in self.adts.iter_mut() {
            adt.variances = std::mem::take(found.get_or_insert_with(id, Default::default));
        }
    }

    /// How a type depends on its arguments before anybody looks at its fields.
    pub fn variances_by_decree(&self, id: AdtId, adt: &Adt) -> Box<[Variance]> {
        let name = self.path(self.number_of(Item::Adt(id)));
        let start = match name.rsplit("::").next() {
            _ if adt.is_phantom => Variance::Covariant,
            Some("UnsafeCell" | "UnsafePinned") if name.starts_with("core::") => Variance::Invariant,
            // That of a world written as text.
            _ if name == "UnsafeCell" => Variance::Invariant,
            _ => Variance::Bivariant,
        };
        // A constant is always the very one, also if no field has it.
        let of_param = |param: &ParamKind| match param {
            ParamKind::Const => Variance::Invariant,
            ParamKind::Lifetime | ParamKind::Type => start,
        };
        adt.params.iter().map(of_param).collect()
    }

    fn note_uses(&self, term: Term, at: Variance, known: &ByItem<AdtId, Box<[Variance]>>, mine: &mut [Variance]) {
        let kind = self.terms.kind(term);
        if let Kind::Param(i) | Kind::Named(i) = kind {
            if let Some(mine) = mine.get_mut(i as usize) {
                *mine = both(*mine, at);
            }
        }
        let of_adt = match kind {
            Kind::Adt(id) => known.get(id).map_or(&[][..], |v| v),
            _ => &[],
        };
        let children = self.terms.children(term);
        for (i, &child) in children.iter().enumerate() {
            let inner = Variance::of_child(kind, i, children.len(), of_adt);
            self.note_uses(child, at.within(inner), known, mine);
        }
    }
}
