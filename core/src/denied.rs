//! Lints that rustc denies without being asked, about bodies: found where the construct is read, so that a program
//! without it does not pay. What is not certain is no
//! finding: a false alarm is worse than none. The levels come from lint.rs.
use super::*;

/// Notes a finding.
#[cold]
pub fn found(g: &G, q: u32, lint: u8, m: impl Into<String>) {
    g.lint.note(g, q, lint, m.into());
}

