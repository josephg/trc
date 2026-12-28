//! What the checker found out, to be compared with what rustc says. Made on demand, never within the time.

use crate::code::ClosureId;
use crate::items::FnId;
use crate::token::Tok;
use crate::types::{ClosureItem, Ty};

/// What Rust does to a value unseen, in the order in which it does it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Adjust {
    /// `*` of a reference or `Box`.
    Deref,
    /// `*Deref::deref(&x)`, or `*DerefMut::deref_mut(&mut x)`.
    Overloaded {
        mutable: bool,
    },
    Ref,
    RefMut,
    RefTwoPhase,
    RawPointer,
    Unsize,
    FnPointer,
    ClosurePointer,
    ConstPointer,
    UnsafePointer,
    /// `!` to any type.
    Never,
}

/// Which text an expression has. A parenthesis around it belongs to it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Span {
    pub first: Tok,
    pub last: Tok,
}

/// The checker writes here if it is asked for facts. Types may be variables: they are resolved at the end.
#[derive(Default)]
pub struct Facts {
    pub exprs: Vec<(Span, Ty, Vec<Adjust>)>,
    pub binds: Vec<(Tok, Ty)>,
    /// Calls by name, methods, overloaded operators and indexes: with all type arguments.
    pub calls: Vec<(Span, FnId, Vec<Ty>)>,
    pub closures: Vec<(Span, ClosureId, ClosureItem)>,
}
