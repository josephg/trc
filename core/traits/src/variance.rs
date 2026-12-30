//! How a type depends on the types within it.
use crate::{items::Variance, term::*};

impl Variance {
    /// What two uses of the same parameter come to.
    pub fn and(self, other: Variance) -> Variance {
        match (self, other) {
            (Variance::Bivariant, _) => other,
            (_, Variance::Bivariant) => self,
            _ if self == other => self,
            _ => Variance::Invariant,
        }
    }
    /// What a place at `inner` within a place at this one comes to.
    pub fn within(self, inner: Variance) -> Variance {
        use Variance::*;
        match (self, inner) {
            (Bivariant, _) | (_, Bivariant) => Bivariant,
            (Covariant, _) => inner,
            (Invariant, _) | (Contravariant, Invariant) => Invariant,
            (Contravariant, Covariant) => Contravariant,
            (Contravariant, Contravariant) => Covariant,
        }
    }
    /// Of the `i`-th of `len` children of a term. `of_adt`: how the type that it names, if it is one, depends on its
    /// arguments.
    pub fn of_child(kind: Kind, i: usize, len: usize, of_adt: &[Variance]) -> Variance {
        use Variance::*;
        match kind {
            Kind::Adt(_) => of_adt.get(i).copied().unwrap_or(Invariant),
            Kind::Ref(Mutability::Not) | Kind::Pointer(Mutability::Not) => Covariant,
            Kind::Slice | Kind::Tuple | Kind::Pattern(_) => Covariant,
            // A lifetime or a type, then what may not vary.
            Kind::Ref(Mutability::Mut) | Kind::Array | Kind::Dyn if i == 0 => Covariant,
            Kind::FnPointer(..) if i + 1 < len => Contravariant,
            Kind::FnPointer(..) => Covariant,
            _ => Invariant,
        }
    }
}
