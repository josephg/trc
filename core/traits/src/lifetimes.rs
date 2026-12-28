//! What an answer says about lifetimes.
use crate::term::Term;

/// A side of a relation between lifetimes.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub enum Side {
    /// The n-th lifetime of the question, counted by place, then of the value.
    At(u16),
    Static,
    /// See `Kind::Named`.
    Named(u32),
    /// A parameter or an associated or opaque type as a whole.
    Type(Term),
}

/// The first lives at least as long as the second.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Debug)]
pub struct Rule(pub Side, pub Side);
