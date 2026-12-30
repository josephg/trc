//! The other errors of a body. Reading one stops at its first error, which costs a correct program nothing. Once an
//! error is certain, the body is read again and again, each time without the parts that were wrong: in their place is
//! a value that fits everywhere. rustc goes on after an error too, and tells of nothing that follows from an earlier
//! one: what mentions a variable whose type nobody knows now is left out here as well.
use crate::attr::open_of;
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::mac::opens;
use crate::spans::head_words;

/// The first token of the `match` and that behind it, if the value of an arm begins at `q`.
pub fn match_of_arm(g: &G, q: u32) -> Option<(u32, u32)> {
    if g.tok(q - 1) != k::FATARROW {
        return None;
    }
    let mut p = q - 1;
    while g.tok(p).kind() != k::LC {
        p = if matches!(g.tok(p).kind(), k::RP | k::RB | k::RC) {
            open_of(g, p)
        } else {
            p
        } - 1;
    }
    let word = head_words(g, p).iter().position(|word| *word == kw(s::MATCH))?;
    Some((p - 1 - word as u32, p + g.tok(p).payload() + 1))
}

/// The tokens `from..to` that are in no bracket between, but the brackets themselves.
fn flat(g: &G, from: u32, to: u32) -> impl Iterator<Item = u32> + '_ {
    let mut p = from;
    std::iter::from_fn(move || {
        let at = p;
        if at >= to {
            return None;
        }
        p += if opens(g.tok(at)) { g.tok(at).payload() } else { 0 } + 1;
        Some(at)
    })
}

/// Behind the parameters of a closure that begins at `from`; `from` itself if there is none.
pub fn behind_parameters(g: &G, from: u32, to: u32) -> u32 {
    let before = |q: &u32| [s::MOVE, s::STATIC, s::ASYNC].iter().any(|word| g.tok(*q) == kw(*word));
    let start = (from..to).find(|q| !before(q)).unwrap_or(to);
    match g.tok(start) {
        k::OROR => start + 1,
        k::OR => flat(g, start + 1, to).find(|q| g.tok(*q) == k::OR).map_or(from, |q| q + 1),
        _ => from,
    }
}
