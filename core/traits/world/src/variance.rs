//! How the types of the world depend on their arguments. The files do not say it, so it is worked out from the fields,
//! as rustc does.
use crate::{by_item::ByItem, World};
use derust_traits::{
    ids::{AdtId, Item},
    items::Variance,
    term::*,
};

/// What a use at `inner` within a use at `outer` comes to.
fn within(outer: Variance, inner: Variance) -> Variance {
    use Variance::*;
    match (outer, inner) {
        (Bivariant, _) | (_, Bivariant) => Bivariant,
        (Covariant, _) => inner,
        (Invariant, _) | (Contravariant, Invariant) => Invariant,
        (Contravariant, Covariant) => Contravariant,
        (Contravariant, Contravariant) => Covariant,
    }
}
/// What two uses come to.
fn both(a: Variance, b: Variance) -> Variance {
    match (a, b) {
        (Variance::Bivariant, _) => b,
        (_, Variance::Bivariant) => a,
        _ if a == b => a,
        _ => Variance::Invariant,
    }
}

impl World {
    /// To be called when all files are read.
    pub(crate) fn work_out_variances(&mut self) {
        let mut found: ByItem<AdtId, Box<[Variance]>> = ByItem::default();
        for (id, adt) in self.adts.iter() {
            // These are so by decree.
            let name = self.path(self.number_of(Item::Adt(id)));
            let start = match name.rsplit("::").next() {
                _ if adt.is_phantom => Variance::Covariant,
                Some("UnsafeCell" | "UnsafePinned") if name.starts_with("core::") => Variance::Invariant,
                _ => Variance::Bivariant,
            };
            found.insert(id, vec![start; adt.params.len()].into());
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

    fn note_uses(&self, term: Term, at: Variance, known: &ByItem<AdtId, Box<[Variance]>>, mine: &mut [Variance]) {
        use Variance::*;
        let children = self.terms.children(term);
        let mut note = |child: Term, how: Variance| self.note_uses(child, within(at, how), known, mine);
        match self.terms.kind(term) {
            Kind::Param(i) | Kind::Named(i) => {
                if let Some(mine) = mine.get_mut(i as usize) {
                    *mine = both(*mine, at);
                }
            }
            Kind::Adt(id) => {
                let variances = known.get(id).map_or(&[][..], |v| v);
                for (i, &child) in children.iter().enumerate() {
                    note(child, variances.get(i).copied().unwrap_or(Invariant));
                }
            }
            Kind::Ref(Mutability::Mut) => {
                note(children[0], Covariant);
                note(children[1], Invariant);
            }
            Kind::FnPointer(..) => {
                let (output, inputs) = children.split_last().expect("what it gives back");
                inputs.iter().for_each(|&input| note(input, Contravariant));
                note(*output, Covariant);
            }
            Kind::Array | Kind::Dyn => {
                note(children[0], Covariant);
                children[1..].iter().for_each(|&child| note(child, Invariant));
            }
            Kind::Ref(Mutability::Not)
            | Kind::Pointer(Mutability::Not)
            | Kind::Slice
            | Kind::Tuple
            | Kind::Pattern(_) => {
                children.iter().for_each(|&child| note(child, Covariant));
            }
            _ => children.iter().for_each(|&child| note(child, Invariant)),
        }
    }
}
