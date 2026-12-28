//! Shared by everybody: from text to structure, as pure functions that know nothing of names or of other files.
//! A mistake here is the same for all programs of the lab, and says nothing about who owns what.
pub mod lex;
pub mod outline;
pub mod parse;
pub mod rules;
pub use lex::*;
pub use outline::*;
pub use parse::*;
