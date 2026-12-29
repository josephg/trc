//! The error for a `match` or another pattern that leaves values out: which, where their type is defined, and an arm
//! that takes them.
use super::*;

/// White space at the start of the line with token `q`.
pub fn indentation(g: &G, q: u32) -> String {
    let at = g.offset(g.srcpos(q));
    let start = g.src[..at]
        .iter()
        .rposition(|c| *c == b'\n' || *c == 0)
        .map_or(0, |newline| newline + 1);
    let is_space = |c: &&u8| matches!(**c, b' ' | b'\t');
    g.src[start..at].iter().take_while(is_space).map(|c| *c as char).collect()
}

