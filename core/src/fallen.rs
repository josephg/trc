//! `never_type_fallback_flowing_into_unsafe`: a value that is never there, as that of `return`, has no type that the
//! program tells, and becomes `!`. In older editions it was `()`. What an `unsafe` operation does may depend on that:
//! `unsafe { mem::zeroed() }` made a `()` and would make a `!` now.
use super::*;

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Call,
    /// A fn that is named and not called there.
    Named,
    Deref,
    Union,
}

/// An operation that needs `unsafe`, at `tok`, and a type that decides what it does.
pub struct Risk {
    tok: u32,
    kind: Kind,
    ty: Ty,
}

impl Fx<'_> {
    /// Notes an operation, if somebody asks for them.
    #[cold]
    pub(super) fn note_risk(&mut self, tok: u32, kind: Kind, ty: Ty) {
        if let Some(facts) = self.lnt.as_mut().filter(|_| ty.is_local()) {
            facts.risks.push(Risk { tok, kind, ty });
        }
    }
}

