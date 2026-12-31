//! Which `a as B` there are, beside what is a coercion. rustc: `CastCheck::do_check`.
use crate::check::Check;
use crate::code::open::Inst;
use crate::door::Door;
use crate::problem::Wrong;
use crate::solve::Tri;
use crate::types::{IntTy, Ty, TyKind};
use derust_traits::term::Kind as TermKind;

/// What a pointer has beside the address.
#[derive(Clone, Copy, PartialEq, Debug)]
enum Beside {
    Nothing,
    Length,
    /// The table of an object, of this type.
    Table(Ty),
    /// Whatever this type wants, a parameter or an associated type.
    Of(Ty),
    /// Its type is not told, or not yet.
    Unknown,
}

impl<W: Door> Check<'_, '_, W> {
    /// Of `Op::Cast`.
    pub fn flags_of_cast(&self, from: Ty, to: Ty) -> u8 {
        let is_address = matches!(self.sol.ty.kind(from), TyKind::Ptr { .. } | TyKind::FnPtr(_) | TyKind::FnDef(..));
        if is_address && matches!(self.sol.ty.kind(to), TyKind::Int(_)) {
            Inst::OF_ADDRESS
        } else {
            0
        }
    }
    /// What is wrong, if `from` can't be cast to `to` and doesn't become that by itself either.
    pub fn bad_cast(&mut self, from: Ty, to: Ty) -> Option<Wrong> {
        let step = Some(Wrong::CastNeedsStep);
        let (kind, wanted) = (self.sol.ty.kind(from), self.sol.ty.kind(to));
        if self.sol.ty.shallow(from) == self.sol.ty.shallow(to) {
            return None;
        }
        let is_number = |kind| matches!(kind, TyKind::Int(_) | TyKind::Float(_));
        match (kind, wanted) {
            (_, TyKind::Bool) => Some(Wrong::NoSuchCastToBool),
            (TyKind::Int(IntTy::U8), TyKind::Char) => None,
            (_, TyKind::Char) => Some(Wrong::CastToChar),

            (TyKind::Ref { to: inner, .. }, TyKind::Int(_) | TyKind::Float(_)) => {
                let _ = inner;
                step
            }
            // `&mut [T; N] as *const T`
            (TyKind::Ref { mutable, to: array }, TyKind::Ptr { mutable: wants, to: element }) => {
                let array = self.sol.ty.shallow(array);
                let fits = match self.sol.ty.kind(array) {
                    TyKind::Array(of, _) => (mutable || !wants) && self.sol.ty.try_unify(of, element),
                    // It may be told later which type that is.
                    _ => self.sol.ty.is_open(array),
                };
                if fits { None } else { step }
            }

            (kind, TyKind::Float(_)) if is_number(kind) => None,
            (TyKind::Bool | TyKind::Char, TyKind::Float(_) | TyKind::Ptr { .. }) => step,
            (TyKind::Ptr { .. } | TyKind::FnPtr(_) | TyKind::FnDef(..), TyKind::Float(_)) => step,
            (TyKind::Float(_), TyKind::Ptr { .. }) => step,

            (TyKind::Bool | TyKind::Char | TyKind::FnPtr(_) | TyKind::FnDef(..), TyKind::Int(_)) => None,
            (kind, TyKind::Int(_)) if is_number(kind) => None,
            (TyKind::Ptr { to: behind, .. }, TyKind::Int(_)) => match self.beside(behind) {
                Beside::Nothing | Beside::Unknown => None,
                _ => step,
            },

            (TyKind::Int(_) | TyKind::FnPtr(_) | TyKind::FnDef(..), TyKind::Ptr { to: behind, .. }) => {
                match self.beside(behind) {
                    Beside::Nothing | Beside::Unknown => None,
                    _ => step,
                }
            }
            (TyKind::Ptr { to: from, .. }, TyKind::Ptr { to, .. }) => {
                match (self.beside(from), self.beside(to)) {
                    (_, Beside::Nothing) | (Beside::Unknown, _) | (_, Beside::Unknown) => None,
                    (Beside::Nothing, _) => Some(Wrong::ThinToWide),
                    (Beside::Length, Beside::Length) => None,
                    (Beside::Table(from), Beside::Table(to)) if self.may_change_object(from, to) => None,
                    (Beside::Of(from), Beside::Of(to)) if self.sol.ty.try_unify(from, to) => None,
                    _ => step,
                }
            }
            _ => Some(Wrong::NoSuchCast),
        }
    }
    /// Raw pointers to objects of one trait: their lifetimes may differ in any way, which no coercion allows.
    pub fn points_to_same_trait(&mut self, from: Ty, to: Ty) -> bool {
        let (TyKind::Ptr { mutable: is, to: from }, TyKind::Ptr { mutable: wants, to }) =
            (self.sol.ty.kind(from), self.sol.ty.kind(to))
        else {
            return false;
        };
        let (from, to) = (self.sol.ty.shallow(from), self.sol.ty.shallow(to));
        let is_same = |a, b| matches!((a, b), (TyKind::Dyn(Some(a), _), TyKind::Dyn(Some(b), _)) if a == b);
        is == wants
            && is_same(self.sol.ty.kind(from), self.sol.ty.kind(to))
            && self.may_change_object(from, to)
    }
    /// Two objects of the same trait, or `to` has none but auto traits.
    fn may_change_object(&mut self, from: Ty, to: Ty) -> bool {
        let principal = |this: &Self, ty: Ty| {
            let terms = &this.sol.ty.a.terms;
            terms.children(ty).iter().copied().find(|part| matches!(terms.kind(*part), TermKind::DynTrait(..)))
        };
        let (Some(of), Some(wanted)) = (principal(self, from), principal(self, to)) else {
            return principal(self, to).is_none();
        };
        let (a, b) = (self.sol.ty.a.terms.kind(of), self.sol.ty.a.terms.kind(wanted));
        let (TermKind::DynTrait(a, _), TermKind::DynTrait(b, _)) = (a, b) else { return true };
        if a != b {
            return false;
        }
        // Only arguments that are told and surely others count.
        let parts = |this: &Self, ty: Ty| this.sol.ty.a.terms.children(ty).to_vec();
        let pairs = parts(self, of).into_iter().zip(parts(self, wanted)).collect::<Vec<_>>();
        pairs.into_iter().all(|(a, b)| self.sol.ty.a.terms.kind(a).is_lifetime() || self.sol.ty.try_unify(a, b))
    }
    /// What a pointer to `ty` has beside its address. rustc: `pointer_kind`.
    fn beside(&mut self, ty: Ty) -> Beside {
        let ty = self.sol.ty.shallow(ty);
        if self.sol.ty.is_open(ty) || self.sol.ty.has_error(ty) {
            return Beside::Unknown;
        }
        match self.sol.ty.kind(ty) {
            TyKind::Str => return Beside::Length,
            _ => match self.sol.ty.head(ty) {
                TermKind::Slice => return Beside::Length,
                TermKind::Dyn => return Beside::Table(ty),
                _ => {}
            },
        }
        let sized = self.sol.lang.sized;
        match self.sol.has(ty, sized) {
            Tri::Yes => return Beside::Nothing,
            Tri::Maybe => return Beside::Unknown,
            Tri::No => {}
        }
        match self.sol.ty.kind(ty) {
            TyKind::Adt(adt, args) => {
                let item = self.sol.adt(adt);
                match item.variants.first().and_then(|v| v.fields.last()).filter(|_| !item.is_enum) {
                    Some(last) => {
                        let last = self.sol.inst_only(last.ty.erased, args);
                        self.beside(last)
                    }
                    None => Beside::Unknown,
                }
            }
            TyKind::Tuple(parts) if parts.len > 0 => {
                let last = self.sol.ty.item(parts, parts.len - 1);
                self.beside(last)
            }
            TyKind::Param(_) => Beside::Of(ty),
            _ if matches!(self.sol.ty.head(ty), TermKind::Assoc(_)) => Beside::Of(ty),
            _ => Beside::Unknown,
        }
    }
}
