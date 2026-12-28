//! Macros by example: `macro_rules!` and `macro`, and the macros that the compiler has itself. Design:
//! docs/design/macros.md.
//!
//! An expansion is a run of tokens in the same index space as the source, behind it (from `X0` on): whoever parses just
//! moves its cursor there and back. Beside each such token is where it comes from, see side.rs and origins.rs.
//!
//! The way of a macro:
//! 1. `define` reads its rules once and makes a `Macro` of them (rule.rs): define.rs, with what is decided for each
//!    variable in behind.rs, misfit.rs and placing.rs.
//! 2. A call is found by its name (lookup.rs, doubts.rs). `macro_rules!` go by the order of the text (scopes.rs), the
//!    others by modules, as items do (imports.rs).
//! 3. `X` expands the call (expander.rs): matching.rs matches the arguments, writing.rs writes the expansion, with the
//!    fragments as fragment.rs puts them, into the piece of the token space that this `X` has (space.rs). What is no
//!    `macro_rules!` goes to builtin.rs or foreign.rs.
//! 4. If no rule fits, no_rule.rs tells why.
//!
//! skim.rs is the grammar that says where a fragment ends. Nothing else in here knows it.
use crate::{
    follow::Ended,
    glob::*,
    lex::*,
    limits,
    load::X0,
    marks::Extent,
    shared::One,
    side::{BodyOf, Context, Origin, Side},
    unstable,
    util::{Alone, Phase, SetOnce, VArr},
};
use std::cell::Cell;
use std::ops::{Deref, Range};
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
use syntax::In;

mod behind;
mod builtin;
mod define;
mod doubts;
mod expander;
mod foreign;
mod fragment;
mod fragments;
mod imports;
mod lookup;
mod matching;
mod misfit;
mod no_rule;
mod placing;
mod rule;
pub mod rules;
mod scopes;
mod shared;
mod skim;
mod space;
pub mod syntax;
mod tokens;
mod writing;

pub use crate::side::DefinedIn;
pub use {
    builtin::*, define::*, expander::*, fragments::*, imports::*, lookup::*, rule::*, scopes::*, shared::*, skim::*,
    space::*, tokens::*,
};
use {matching::*, placing::*, writing::*};
