//! A place in a `HashMap`, an `Rc` or the like is assigned to or borrowed for a change: their traits `Index` and
//! `Deref` only show it. What is marked is all of the place, or the assignment.
use super::*;
use crate::fail::{Applicability, Edit, Remark};
use crate::marks::Extent;

/// What is changed: from `start` to `end`. `sign`: that of an assignment, whose value ends at `end`.
struct Change {
    start: u32,
    end: u32,
    sign: Option<u32>,
}

fn assigns(word: u32) -> bool {
    matches!(word.kind(), k::EQ | k::MULEQ..=k::OREQ)
}

/// Behind the fields and indices of the place that begins at `start`.
fn behind_place(g: &G, start: u32) -> u32 {
    let mut q = start;
    while g.tok(q) == k::STAR {
        q += 1;
    }
    q = g.behind_tree(q);
    loop {
        let is_field = g.tok(q) == k::DOT && !matches!(g.tok(q + 2).kind(), k::LP | k::PATH);
        q = match g.tok(q).kind() {
            k::LB => g.behind_tree(q),
            _ if is_field => q + 2,
            _ => return q,
        };
    }
}

/// The sign of the assignment around `at`, if that is in its value.
fn sign_before(g: &G, at: u32) -> Option<u32> {
    let mut sign = None;
    let mut q = at;
    loop {
        q -= 1;
        match g.tok(q).kind() {
            k::RP | k::RB | k::RC | k::NTC => q = crate::attr::open_of(g, q),
            k::LP | k::LB | k::LC | k::SEMI | k::COMMA | k::EOF | k::FATARROW => return sign,
            _ if g.tok(q) == kw(s::LET) => return None,
            _ if assigns(g.tok(q)) => sign = Some(q),
            _ => {}
        }
    }
}

/// What is changed at `at`: that is within the place, or behind it.
fn change(g: &G, at: u32, is_index: bool) -> Change {
    // The value of a block may be told of where that begins.
    let at = at + matches!(g.tok(at).kind(), k::LC | k::SEMI) as u32;
    let is_index_there = g.tok(at).kind() == k::LB;
    let sign = if is_index_there { None } else { sign_before(g, at) };
    let start = crate::attr::start_of(g, sign.unwrap_or(at));
    let is_sign = |q: &u32| matches!(g.tok(*q).kind(), k::AND | k::BANG | k::MINUS) || g.tok(*q) == kw(s::MUT);
    let start = (start..).find(|q| !is_sign(q)).unwrap();
    let end = behind_place(g, start);
    let sign = sign.or(Some(end).filter(|q| assigns(g.tok(*q))));
    // `m[&1][0] = 2` borrows `m[&1]`, which is what `[0]` is asked of.
    let has_index = || (start..at).any(|q| g.tok(q).kind() == k::LB);
    let is_behind_index = is_index_there && (!is_index || has_index());
    if let Some(sign) = sign.filter(|_| !is_behind_index) {
        return Change { start, end: g.skip_expr(sign + 1), sign: Some(sign) };
    }
    if g.tok(start - 1) == kw(s::MUT) && g.tok(start - 2) == k::AND {
        return Change { start: start - 2, end, sign: None };
    }
    let is_method = g.tok(at - 1) == k::DOT && g.tok(at).kind() == k::IDENT;
    let end = if is_behind_index {
        at
    } else if is_method {
        at - 1
    } else {
        end
    };
    Change { start, end, sign: None }
}

/// The `[` of `m[key]`, which is all there is from `start` to `end`.
fn only_index(g: &G, start: u32, end: u32) -> Option<u32> {
    let open = crate::attr::open_of(g, Some(end - 1).filter(|q| g.tok(*q).kind() == k::RB)?);
    (open > start).then_some(open)
}

impl Fx<'_> {

}
