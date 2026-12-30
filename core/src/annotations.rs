//! What rustc says where nothing tells a type: which variable or type parameter it is of, and how to give it.
use super::*;

/// A type parameter that a call or a value left open.
#[derive(Clone, Copy)]
pub struct Origin {
    /// The variable that stands for it.
    pub var: Ty,
    /// The fn, struct or enum, and which of its parameters it is.
    pub owner: Def,
    pub param: u32,
    /// The `(` of the call, or the last token of the path.
    pub tok: u32,
}
