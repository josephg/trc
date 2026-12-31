//! What the checker has to know of types beside what `core/body` has told: only once something is wrong, as it costs.
//! Associated types in fields stay as they are, as there is no solver here.
use derust_body::code::{ClosureId, Code, InstId, Op};
use derust_body::door::Door;
use derust_body::types::{kind, length_of, Ty, TyKind};
use derust_traits::term::Kind as TermKind;
use derust_traits::terms::Terms;

pub struct Types<'a, W> {
    pub door: &'a W,
    pub terms: Terms<'a>,
}
impl<'a, W: Door> Types<'a, W> {
    pub fn new(door: &'a W) -> Self {
        Types { door, terms: Terms::new(door.terms()) }
    }
    /// The type of a field of a struct, enum or union.
    pub fn field(&mut self, ty: Ty, variant: u32, field: u32) -> Option<Ty> {
        let TyKind::Adt(adt, _) = kind(&self.terms, ty) else {
            return None;
        };
        let of = Door::adt(self.door, adt).variants[variant as usize].fields[field as usize]
            .ty
            .erased;
        let args = self.terms.children(ty).to_vec();
        Some(self.terms.map(of, &mut |terms, part, _| match terms.kind(part) {
            TermKind::Param(n) => args.get(n as usize).copied(),
            _ => None,
        }))
    }
    /// Calls that never come back, as there is no value of the type that they have, though it is not `!`.
    pub fn endless_calls(&mut self, code: &Code) -> Vec<(ClosureId, InstId)> {
        let mut found = vec![];
        for (n, f) in code.fns.iter().enumerate() {
            for (i, inst) in f.insts.iter().enumerate() {
                if inst.op == Op::Call && self.is_empty(inst.ty.term(), 0) {
                    found.push((ClosureId::new(n), InstId::new(i)))
                }
            }
        }
        found
    }
    /// Whether no value of this type can be there. `depth`: what lies so deep counts as if there were one.
    fn is_empty(&mut self, ty: Ty, depth: u32) -> bool {
        const DEEP: u32 = 12;
        match kind(&self.terms, ty) {
            _ if depth > DEEP => false,
            TyKind::Never => true,
            TyKind::Tuple(_) => self
                .terms
                .children(ty)
                .to_vec()
                .into_iter()
                .any(|of| self.is_empty(of, depth + 1)),
            TyKind::Array(of, len) => {
                length_of(self.door.terms(), len).is_some_and(|n| n > 0) && self.is_empty(of, depth + 1)
            }
            TyKind::Adt(adt, _) => {
                let adt = Door::adt(self.door, adt);
                let mut is_empty_with = |variant: usize| {
                    (0..adt.variants[variant].fields.len()).any(|field| {
                        self.field(ty, variant as u32, field as u32)
                            .is_some_and(|of| self.is_empty(of, depth + 1))
                    })
                };
                !adt.inhabited && !adt.is_union && (0..adt.variants.len()).all(&mut is_empty_with)
            }
            _ => false,
        }
    }
}
