//! Where the tables end that have a fixed size, and what happens there. None of them grows, and one that is full says
//! so: an error ends the compilation, and a process that stays asks for another one to go on, as only what is left of
//! earlier builds may have filled it.
//!
//! `DERUST_TABLES=types=1000,impls=20` makes tables small, for tests/full_tables.py: in a project there is room for so
//! many more than the library has. The names are those of `Shared` and of the tables in `project::tables`.
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;

/// What all crates of a project take from, beside the tables with rows for each of `VArr`.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Shared {
    /// Rows for the windows of crates, and how many crates there may be, each reading of one counted.
    Rows,
    Crates,
    /// Impls by trait and kind of type.
    Impls,
    Types,
    /// The text of files and their tokens; the text that macros make, and their expansions.
    Text,
    Tokens,
    MadeText,
    Expansions,
    Symbols,
    /// Pieces of machine code, and their bytes.
    Buffers,
    Code,
}
use Shared::*;
const ALL: [(Shared, &str, usize); 11] = [
    (Rows, "rows", crate::shared::ITEMS),
    (Crates, "crates", crate::shared::CRATES),
    (Impls, "impls", crate::shared::IMPLS),
    (Types, "types", crate::types::LOCAL as usize - 1),
    (Text, "text", crate::load::MADE),
    (Tokens, "tokens", crate::load::TOKS),
    // The end of the text, which is as long as was asked for.
    (MadeText, "made_text", usize::MAX),
    (Expansions, "expansions", crate::lex::XMAX),
    (Symbols, "symbols", usize::MAX),
    (Buffers, "buffers", crate::shared::BUFFERS),
    (Code, "code", crate::shared::CODE),
];
static ENDS: [AtomicUsize; ALL.len()] = {
    let mut ends = [const { AtomicUsize::new(0) }; ALL.len()];
    let mut i = 0;
    while i < ALL.len() {
        assert!(ALL[i].0 as usize == i);
        ends[i] = AtomicUsize::new(ALL[i].2);
        i += 1;
    }
    ends
};
/// No number of `of` may be this or larger.
#[inline]
pub fn end(of: Shared) -> usize {
    ENDS[of as usize].load(Relaxed)
}
/// The library has taken `used` of it.
pub fn begins_at(of: Shared, used: usize) {
    let (_, name, usual) = ALL[of as usize];
    ENDS[of as usize].store(room(name, used).unwrap_or(usual).min(usual), Relaxed);
}
/// The end that `DERUST_TABLES` gives to table `name`, of which `used` rows are taken.
pub fn room(name: &str, used: usize) -> Option<usize> {
    static ASKED: OnceLock<Vec<(String, usize)>> = OnceLock::new();
    let asked = ASKED.get_or_init(|| {
        let text = std::env::var("DERUST_TABLES").unwrap_or_default();
        let one = |x: &str| {
            x.split_once('=')
                .and_then(|(name, n)| Some((name.to_string(), n.parse().ok()?)))
        };
        let words = text.split(',').filter(|x| !x.is_empty());
        words
            .map(|x| one(x).unwrap_or_else(|| panic!("DERUST_TABLES has `{x}`, which is not NAME=NUMBER")))
            .collect()
    });
    asked.iter().find(|x| x.0 == name).map(|x| used + x.1)
}

static FULL: OnceLock<&str> = OnceLock::new();
/// A table that the whole process shares is full. Many ask with `guard` whether something is right, for whom an error
/// is an answer: so it is noted as well, and nothing that is made from here on counts.
#[cold]
#[inline(never)]
pub fn is_full(what: &'static str) -> ! {
    is_full_at(0, what)
}
/// For the tables: `of_process` says whether it is one that the whole process shares.
pub fn when_full(what: &'static str, of_process: bool) -> ! {
    if of_process {
        is_full(what)
    }
    crate::glob::fail(0, what)
}
/// The same, found at token `tok`.
#[cold]
#[inline(never)]
pub fn is_full_at(tok: u32, what: &'static str) -> ! {
    let _ = FULL.set(what);
    crate::glob::fail(tok, what)
}
/// The same, for who tells it in another way.
pub fn note_full(what: &'static str) {
    let _ = FULL.set(what);
}
static TOLD: AtomicBool = AtomicBool::new(false);
/// The error `message` is told.
#[inline]
pub fn is_told(message: &str) {
    if full() == Some(message) {
        TOLD.store(true, Relaxed);
    }
}
/// Tells what is full, unless that was done.
#[cold]
pub fn tell() {
    if let Some(what) = full().filter(|_| !TOLD.load(Relaxed)) {
        crate::opts::error(what, "");
    }
}
/// What was full, if anything was.
pub fn full() -> Option<&'static str> {
    FULL.get().copied()
}
