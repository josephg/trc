//! Are the patterns of a `match` exhaustive, and is that of a `let` irrefutable? After rustc_pattern_analysis: a matrix
//! of the rows and the places they look at is taken apart column by column, until no row is left (a value nobody
//! covers) or no column. `match_` settles the common cases while it reads; the rest waits here until the types of the
//! body are known.
use super::{
    pat::{Pn},
    *,
};

#[path = "ranges.rs"]
mod ranges;
#[path = "uncovered.rs"]
pub mod uncovered;
#[path = "witnesses.rs"]
mod witnesses;

/// Patterns to check: the nodes of each row follow each other. `ty`: of the scrutinee; `valid`: it is known to hold a
/// value, so that variants of empty types cannot be there.
pub struct Chk {
    ty: Ty,
    valid: bool,
    tk: u32,
    what: u8,
    nodes: Vec<Pn>,
}
 // per column a node, or NONE

/// For the lint `unreachable_patterns`. An arm: the `match` it is of, its place, its nodes with their places, and
/// whether it has a guard. If it was read as several, all nodes at the top are rows.
#[derive(Clone)]
pub struct Arm {
    on: u32,
    tk: u32,
    nodes: Vec<Pn>,
    at: Vec<u32>,
    guard: bool,
}
/// The arms of a `match`, or one other pattern; the type; and is there surely a value?
pub struct Arms {
    ty: Ty,
    valid: bool,
    l: Vec<Arm>,
}
