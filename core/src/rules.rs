//! The lint `unused_macro_rules`: the rules of a `macro_rules!` that no call takes. Only read if something asks for it, see lint.rs.
//! Then all is known that the macros made: each call is matched once more.
use super::*;
use crate::{collect, lint::{close, regions}};

struct Defined {
    macro_: Macro,
    /// Where each rule begins, and whether it was taken, or is only there to tell an error.
    rules: Vec<(u32, bool)>,
    called: bool,
}

/// The places and messages, for all macros of this crate that others cannot see.
pub fn unused(g: &G) -> Vec<(u32, String)> {
    let mut all: Vec<Defined> = definitions(g).into_iter().filter_map(|(name, open)| defined(g, name, open)).collect();
    calls(g, &mut all);
    let mut found = vec![];
    // One that is never called has a lint of its own.
    for d in all.iter().filter(|d| d.called) {
        for (i, rule) in d.rules.iter().enumerate().filter(|r| !r.1.1) {
            found.push((rule.0, format!("rule #{} of macro `{}` is never used", i + 1, g.name(d.macro_.name))));
        }
    }
    found
}

/// The macros in the files: the name and the bracket that opens the rules.
fn definitions(g: &G) -> Vec<(u32, u32)> {
    let mut list = vec![];
    for (a, b) in regions(g, false) {
        for q in a..b {
            if g.tok(q) != tok(k::MACID, s::MACRO_RULES) || g.tok(q + 1) != k::BANG || g.tok(q + 2) & 63 != k::IDENT { continue; }
            let open = collect::call_group(g, q);
            let name = g.tok(q + 2) >> 6;
            if opens(g.tok(open)) && !g.name(name).starts_with('_') && collect::item_attr(g, q, "macro_export").is_none() { list.push((name, open)); }
        }
    }
    list
}
fn defined(g: &G, name: u32, open: u32) -> Option<Defined> {
    let macro_ = guard(|| define(g, name, open, GLOBAL, 0)).ok()?;
    let mut rules = vec![];
    let mut q = open + 1;
    for _ in &macro_.arms {
        let written = close(g, q) + 2;
        rules.push((q, tells_error(g, written)));
        q = close(g, written) + 2;
    }
    Some(Defined { macro_, rules, called: false })
}
/// Is there a `compile_error!(..)` in the brackets at `open`?
fn tells_error(g: &G, open: u32) -> bool {
    (open..close(g, open)).any(|q| g.tok(q) == tok(k::MACID, s::COMPILE_ERROR) && g.tok(q + 1) == k::BANG && opens(g.tok(q + 2)))
}

/// Marks the rules that the calls take, in the files and in what macros made.
fn calls(g: &G, all: &mut [Defined]) {
    let mut x = X::new(g);
    for (a, b) in regions(g, true) {
        let mut q = a;
        while q < b {
            let t = g.tok(q);
            if t & 63 != k::MACID || g.tok(q + 1) != k::BANG { q += if t & 63 == k::GAP { (t >> 6).max(1) } else { 1 }; continue; }
            let open = collect::call_group(g, q);
            if !opens(g.tok(open)) { q += 1; continue; }
            // What is in rules is no call yet.
            if t >> 6 == s::MACRO_RULES { q = close(g, open) + 1; continue; }
            for d in all.iter_mut().filter(|d| d.macro_.name == t >> 6) {
                let end = close(g, open);
                let taken = d.macro_.arms.iter().position(|arm| guard(|| x.run(arm, open + 1, end, q)).unwrap_or(false));
                if let Some(i) = taken { (d.rules[i].1, d.called) = (true, true); }
            }
            q += 1;
        }
    }
}
