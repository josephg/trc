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

/// Where what is called by the `(` at `open` is named, and what it is.
fn callee(g: &G, open: u32) -> (u32, &'static str) {
    let start = crate::spans::primary_start(g, open);
    let last = open - 1;
    let generic = matches!(g.tok(last), k::GT | k::SHR);
    let name = if generic {
        crate::spans::open_angle(g, last) - 2
    } else {
        last
    };
    if g.tok(name - 1) == k::DOT {
        return (name, "method");
    }
    let is_type = |q: u32| g.tok(q).kind() == k::IDENT && g.name(g.tok(q).payload()).starts_with(char::is_uppercase);
    let what = if g.tok(name).kind() == k::IDENT && !is_type(name) {
        "function"
    } else if name > start + 1 && is_type(name - 2) || ["Some", "Ok", "Err"].contains(&g.name(g.tok(name).payload())) {
        "enum variant"
    } else {
        "struct"
    };
    (start, what)
}

/// Is what the arguments that end at `close` are for called as a method?
pub fn is_method(g: &G, close: u32) -> bool {
    g.tok(close).kind() == k::RP && callee(g, open_of(g, close)).1 == "method"
}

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

/// Where the parts begin that commas between `from` and `to` separate.
pub fn list(g: &G, from: u32, to: u32) -> Vec<u32> {
    std::iter::successors(Some(from), |p| Some(part_end(g, *p, to) + 1))
        .take_while(|p| *p < to)
        .collect()
}

/// The comma that ends the expression at `from`, or `close`. Those between the parameters of a closure do not count.
pub fn part_end(g: &G, from: u32, close: u32) -> u32 {
    let start = behind_parameters(g, from, close);
    of_expression(g, start, close).find(|q| g.tok(*q) == k::COMMA).unwrap_or(close)
}

/// As `flat`, and without what is between the `<` and `>` of generic arguments, as `f::<A, B>` and `<T as Trait>::f`.
fn of_expression(g: &G, from: u32, to: u32) -> impl Iterator<Item = u32> + '_ {
    let mut behind = from;
    flat(g, from, to).filter(move |q| {
        if *q < behind {
            return false;
        }
        if g.tok(*q) == k::LT && (*q == from || !crate::spans::ends_operand(g.tok(*q - 1))) {
            behind = guard(|| g.skip_angles(*q)).unwrap_or(*q);
        }
        true
    })
}

/// The names in the quoted parts of a message.
pub fn words(text: &str) -> Vec<&str> {
    let quoted = text.split('`').skip(1).step_by(2);
    quoted
        .flat_map(|part| part.split(|c: char| !c.is_alphanumeric() && c != '_'))
        .filter(|word| !word.is_empty())
        .collect()
}
