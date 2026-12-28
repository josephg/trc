//! TRIAL 0h, not to land: which bodies are read, and which of them anybody ever asks for as instructions.
//! `DERUST_WANTED=FILE` appends one line for each process.
use crate::glob::{FnId, G};
use crate::keys::Key;
use crate::lex::Token;
use std::collections::HashMap;
use std::io::Write;
use std::sync::{LazyLock, Mutex};

#[derive(Clone, Copy, PartialEq)]
pub enum Why {
    Read = 1,
    Code = 2,
    /// The inliner has looked at it.
    Inline = 4,
    Constant = 8,
    /// `mention` goes through it for the constants it names.
    Mention = 16,
}
static FILE: LazyLock<Option<String>> = LazyLock::new(|| std::env::var("DERUST_WANTED").ok());
/// By row and whose it is: what happened to it, and its tokens.
static SEEN: LazyLock<Mutex<HashMap<(char, usize), (u8, u32)>>> = LazyLock::new(Default::default);

pub fn note(g: &G, f: FnId, why: Why) {
    if FILE.is_none() || !g.fns[f].has_body() {
        return;
    }
    let whose = if g.in_project() {
        if crate::shared::crate_of_row(f.row() as u32) == 0 { 's' } else { 'o' }
    } else if f < g.base.fns {
        's'
    } else if f < g.dfn0.peek() {
        'o'
    } else {
        'd'
    };
    let tokens = g.tok(g.fns[f].body()).payload();
    let mut seen = SEEN.lock().unwrap();
    let x = seen.entry((whose, f.row())).or_insert((0, tokens));
    x.0 |= why as u8;
}
pub fn tell() {
    let Some(file) = &*FILE else { return };
    let seen = SEEN.lock().unwrap();
    let mut line = format!("{}", std::env::var("CARGO_CRATE_NAME").unwrap_or("-".into()));
    for whose in ['o', 'd', 's'] {
        for (name, mask) in [("read", 1), ("code", 2), ("inline", 4), ("const", 8), ("mention", 16), ("wanted", 2 | 4 | 8), ("read+wanted", 0)] {
            let hits = seen.iter().filter(|x| x.0 .0 == whose && if mask == 0 { x.1 .0 & 1 != 0 && x.1 .0 & 14 != 0 } else { x.1 .0 & mask != 0 });
            let (n, t) = hits.fold((0u64, 0u64), |s, x| (s.0 + 1, s.1 + x.1 .1 as u64));
            line += &format!(" {whose}:{name}={n}/{t}");
        }
    }
    let mut f = std::fs::OpenOptions::new().append(true).create(true).open(file).unwrap();
    writeln!(f, "{line}").unwrap();
}
