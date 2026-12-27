//! The names of the types of closures and of blocks like `async {}`: they are told by where they are written, as
//! `{closure@src/main.rs:2:13: 2:16}`.
use crate::fail::unless_wrong;
use crate::glob::*;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::marks::Extent;
use crate::report::Stretch;

/// The name of the type of `of`.
#[cold]
pub fn name(g: &G, of: &Clo) -> String {
    let word = kind(g, of);
    match written(g, of) {
        Some(place) => format!("{{{word}@{place}}}"),
        None => format!("{{{word}}}"),
    }
}

fn kind(g: &G, of: &Clo) -> &'static str {
    match of.kind.peek() {
        CloKind::Async if of.asy => "async closure body",
        CloKind::Async => "async block",
        CloKind::Gen => "gen block",
        CloKind::AsyncGen => "async gen block",
        CloKind::Coroutine => "coroutine",
        CloKind::StaticCoroutine => "static coroutine",
        _ if g.old_spot(of.tok).is_none() && g.tok(of.tok) == kw(s::ASYNC) => "async closure",
        _ => "closure",
    }
}

/// The file, and from where to where the words before the body are, or for the body of an `async` closure that itself.
fn written(g: &G, of: &Clo) -> Option<String> {
    if of.tok == 0 || g.old_spot(of.tok).is_some() {
        return None;
    }
    let first = g.tok(of.tok);
    let extent = if of.kind.peek() == CloKind::Async && of.asy {
        Extent::Thing
    } else if matches!(of.kind.peek(), CloKind::Async | CloKind::Gen | CloKind::AsyncGen) {
        // The future of an `async fn` begins at none of these words.
        (first == kw(s::ASYNC) || first.payload() == s::GEN && matches!(first.kind(), k::IDENT | k::KW))
            .then_some(Extent::Scrutinee)?
    } else if matches!(first, k::OR | k::OROR) || first.kind() == k::KW {
        Extent::Closure
    } else {
        return None;
    };
    let place = unless_wrong(|| Stretch::of(g, of.tok, extent, ""))??;
    let (from, to) = (g.line(place.file, place.start), g.line(place.file, place.end));
    Some(format!("{}:{}:{}: {}:{}", place.file.path, from.0, from.1, to.0, to.1))
}

/// `{closure@src/main.rs:2:13: 2:16}` as `{closure@main.rs:2:13}`, which is how a label says it.
#[cold]
pub fn shortened(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some((before, behind)) = rest.split_once('@') {
        let is_name = before
            .rfind('{')
            .is_some_and(|at| before[at + 1..].bytes().all(|c| c.is_ascii_lowercase() || c == b' '));
        out += before;
        out.push('@');
        rest = behind;
        let Some((place, after)) = behind.split_once('}').filter(|_| is_name) else {
            continue;
        };
        let Some((start, _)) = place.rsplit_once(": ") else {
            continue;
        };
        out += start.rsplit('/').next().unwrap_or(start);
        out.push('}');
        rest = after;
    }
    out + rest
}
