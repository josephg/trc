//! What was meant by a method, field or variant that a type does not have: rustc proposes one with a similar name, or
//! says which ones there are. The words are only made when an error is certain and the body is read once
//! more for it; see recover.rs.
use super::*;
use std::collections::HashMap;

/// Fns and constants of impls and traits, sorted by name.
pub type Members = Vec<Member>;

/// A fn or constant with its name.
#[derive(Clone, Copy)]
pub struct Member {
    pub name: u32,
    pub def: Def,
}

/// A method that is often looked for under another name, as the library says.
pub struct Other {
    pub def: Def,
    /// By `#[rustc_confusables(..)]`, not by `#[doc(alias = ..)]`.
    pub is_confusable: bool,
}

/// The fns of `members` by such names.
pub type OtherNames = HashMap<String, Vec<Other>>;
