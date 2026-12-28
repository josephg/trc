//! What macro, attribute or label was meant by a name that is not found. Only for errors.
use crate::around::opener;
use crate::attr::{head_of, open_of};
use crate::distance::best_match;
use crate::fail::{Labelled, Remark};
use crate::glob::*;
use crate::labels::Derived;
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::mac::{CORE, MACSYM};
use crate::marks::Extent;
use crate::report::Stretch;
use crate::similar::{note, replaced};
use std::collections::BTreeMap;

/// Macros of the library that are attributes.
const ATTRIBUTES: [&str; 11] = [
    "autodiff_forward",
    "autodiff_reverse",
    "bench",
    "cfg_accessible",
    "cfg_eval",
    "define_opaque",
    "derive",
    "derive_const",
    "global_allocator",
    "test",
    "test_case",
];
pub const DERIVES: [&str; 9] = ["Clone", "Copy", "Debug", "Default", "Eq", "Hash", "Ord", "PartialEq", "PartialOrd"];

/// Is there a macro `name` that could be called at `tok`?
pub fn is_macro(g: &G, tok: u32, name: &str) -> bool {
    !DERIVES.contains(&name) && (known(g).contains_key(name) || written_before(g, tok).contains_key(name))
}

/// What is said of the name at `tok`, which is no macro of this kind.
pub fn proposals(g: &G, msg: &str, tok: u32) -> Vec<Remark> {
    let name = msg.split('`').nth(1).unwrap_or("");
    if msg.starts_with("cannot find attribute `") {
        let text = "a built-in attribute with a similar name exists";
        return best_match(crate::forms::BUILTIN, name, None)
            .map(|best| replaced(text, tok, best))
            .into_iter()
            .collect();
    }
    let kind = if msg.starts_with("cannot find derive macro `") {
        "derive macro"
    } else if msg.starts_with("cannot find macro `") {
        "macro"
    } else {
        return vec![];
    };
    // Where each is defined, or 0.
    let mut found = known(g);
    found.retain(|name, _| DERIVES.contains(name) == (kind == "derive macro"));
    if kind == "macro" {
        found.extend(written_before(g, tok));
    }
    let names: Vec<&str> = found.keys().copied().collect();
    let Some(best) = best_match(&names, name, None).filter(|best| *best != name) else {
        return vec![];
    };
    let at = Some(found[best]).filter(|at| *at != 0 && Stretch::of(g, *at, Extent::Head, "").is_some());
    let place = at.map(|tok| Labelled { tok, extent: Extent::Head, label: String::new() });
    let defined = place.map(|place| note(format!("similarly named {kind} `{best}` defined here"), vec![place]));
    let help = replaced(&format!("a {kind} with a similar name exists"), tok, best);
    defined.into_iter().chain([help]).collect()
}

/// The macros that every module has.
fn known(g: &G) -> BTreeMap<&str, u32> {
    let mut all = BTreeMap::new();
    let prelude = if g.prel.peek() == 0 {
        NONE
    } else {
        g.prel_in(g.root.peek())
    };
    let owners = [CORE, g.root.peek(), if prelude == NONE { CORE } else { prelude }];
    let mut owned = owners.map(|owner| crate::similar::names_of(g, owner)).concat();
    owned.sort_unstable();
    owned.dedup();
    for sym in owned.into_iter().filter(|sym| sym & MACSYM != 0) {
        let def = owners.iter().map(|owner| g.lookup(*owner, sym, 0)).find(|def| def.is_some());
        let Some(def) = def.filter(|def| dk(*def) == d::MACRO) else {
            continue;
        };
        let name = g.name(sym & !MACSYM);
        if !name.starts_with("__") && !ATTRIBUTES.contains(&name) {
            all.insert(name, definition(g, di(def)));
        }
    }
    all
}

/// Where macro `i` is defined, or 0.
fn definition(g: &G, i: usize) -> u32 {
    // Those of the library are not read for that.
    let (open, native) = if i < g.mac.defs.len() {
        (g.mac.defs[i].open, g.mac.defs[i].native)
    } else {
        (g.mac_of(i).open, g.mac_of(i).native)
    };
    if open == 0 || native != crate::mac::Native::No || !matches!(g.tok(open).kind(), k::LC | k::LP | k::LB) {
        return 0;
    }
    if g.tok(open - 2) == k::BANG {
        return open - 3;
    }
    let is_macro = |q: &u32| g.tok(*q) == kw(s::MACRO) || g.tok_text(g.tok(*q)) == "macro";
    (open.saturating_sub(4)..open).rev().find(is_macro).map_or(0, |q| head_of(g, q))
}

/// The `macro_rules` in front of `tok` that hold there, by their name.
fn written_before(g: &G, tok: u32) -> BTreeMap<&str, u32> {
    let mut all = BTreeMap::new();
    let mut p = tok;
    while tok < crate::X0 && !matches!(g.tok(p).kind(), k::EOF) {
        if g.tok(p + 1) == k::BANG && g.tok_text(g.tok(p)) == "macro_rules" && g.tok(p + 2).kind() == k::IDENT {
            all.entry(g.name(g.tok(p + 2).payload())).or_insert(p);
        }
        p = if matches!(g.tok(p - 1).kind(), k::RP | k::RB | k::RC) {
            open_of(g, p - 1)
        } else {
            p - 1
        };
    }
    all
}

/// `use of undeclared label `'a`` at `tok`: the label that was meant, if one is like it.
pub fn label(g: &G, tok: u32) -> Option<Derived> {
    let name = format!("'{}", g.name(g.tok(tok).payload()));
    let (mut open, mut is_reachable) = (tok, true);
    let (at, label) = loop {
        open = opener(g, open);
        if tok >= crate::X0 || matches!(g.tok(open).kind(), k::EOF) {
            return None;
        }
        if g.tok(open).kind() != k::LC {
            continue;
        }
        // Up to the start of the statement: `'a: while b(|| c) {`, or `|a| {`.
        let mut q = open;
        while !matches!(g.tok(q - 1).kind(), k::SEMI | k::LC | k::RC | k::LP | k::COMMA | k::EQ | k::EOF) {
            q = if g.tok(q - 1).kind() == k::RP {
                open_of(g, q - 1)
            } else {
                q - 1
            };
            if g.tok(q) == kw(s::FN) {
                return None;
            }
            is_reachable &= !matches!(g.tok(q), k::OR | k::OROR) && g.tok(q) != kw(s::ASYNC);
            if g.tok(q).kind() == k::LIFE && g.tok(q + 1) == k::COLON {
                break;
            }
        }
        if g.tok(q).kind() != k::LIFE || g.tok(q + 1) != k::COLON {
            continue;
        }
        let label = format!("'{}", g.name(g.tok(q).payload()));
        if best_match(&[&label], &name, None).is_some() {
            break (q, label);
        }
    };
    let text = if is_reachable {
        "a label with a similar name is reachable"
    } else {
        "a label with a similar name exists but is unreachable"
    };
    let place = Labelled { tok: at, extent: Extent::Token, label: text.into() };
    let help = format!("help: try using similarly named label: `{label}`");
    Some(Derived {
        beside: is_reachable.then_some(help).into_iter().collect(),
        places: vec![place],
        ..Derived::default()
    })
}
