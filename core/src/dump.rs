//! `#[rustc_dump_..]`: what rustc says about an item for its own tests, always as an error. Known here is the size and
//! alignment of a type; for the others only the place and the arguments are checked, and the error says that they are
//! not supported.
use crate::attr::{malformed, placed, refuse, stays, ADTS, CONST, FNS, IMPL, STATIC, TRAIT, TYPE};
use crate::glob::{fail, guard, show, t, CompileError, Ty, G};
use crate::lex::Token;
use crate::lex::{k, kw, s};
use crate::mac::RUSTC;

/// Where rustc tells what it was asked for.
#[derive(Clone, Copy, PartialEq)]
enum At {
    Attribute,
    Item,
    /// an attribute of the crate
    Crate,
}
use At::*;

const WITH_BOUNDS: u32 = ADTS | TRAIT | FNS | TYPE | CONST | IMPL;
/// Name (without `rustc_dump_`), what it may be before, where the answer is.
const DUMPS: [(&str, u32, At); 13] = [
    ("clauses", WITH_BOUNDS, Item),
    ("def_parents", FNS, Item),
    ("def_path", FNS | STATIC | IMPL, Attribute),
    ("generics", WITH_BOUNDS, Item),
    ("hidden_type_of_opaques", 0, Crate),
    ("inferred_outlives", ADTS | TYPE, Item),
    ("item_bounds", TYPE, Item),
    ("object_lifetime_defaults", WITH_BOUNDS, Item),
    ("symbol_name", FNS | STATIC | IMPL, Attribute),
    ("user_args", FNS, Item),
    ("variances", ADTS | FNS, Item),
    ("variances_of_opaques", 0, Crate),
    ("vtable", IMPL | TYPE, Item),
];
const LAYOUT: [&str; 6] = ["align", "backend_repr", "debug", "homogeneous_aggregate", "largest_niche", "size"];

/// The attribute `rustc_dump_{name}` at `p`, which ends before `end`.
#[cold]
pub fn attribute(g: &G, p: u32, end: u32, name: &str) {
    if name == "layout" {
        return layout_attribute(g, p, end);
    }
    let Some(&(_, places, at)) = DUMPS.iter().find(|d| d.0 == name) else {
        return refuse(g, end, p, format!("cannot find attribute `rustc_dump_{name}` in this scope"));
    };
    if p + 1 != end {
        malformed(g, p, end);
    }
    g.needs(p, RUSTC);
    if !g.feature("rustc_attrs") {
        return;
    }
    let inner = g.tok(p - 1).kind() == k::LB && g.tok(p - 2) == k::BANG;
    if at == Crate && !inner {
        refuse(g, end, p, format!("the `rustc_dump_{name}` attribute can only be used on the crate"));
    }
    if at != Crate {
        placed(g, p, end, places);
    }
    // `needs` tells it otherwise.
    if g.feature("rustc_attrs") && stays(g, end, p) {
        fail(if at == Item { item(g, end) } else { p }, format!("unsupported attribute `rustc_dump_{name}`"));
    }
}
fn layout_attribute(g: &G, p: u32, end: u32) {
    let list = g.tok(p + 1).kind() == k::LP && p + 2 + g.tok(p + 1).payload() == end;
    if !list {
        malformed(g, p, end);
    }
    g.needs(p, RUSTC);
    let mut q = p + 2;
    while q + 1 < end {
        let known = g.tok(q).kind() == k::IDENT && LAYOUT.contains(&g.name(g.tok(q).payload()));
        if !known || q + 2 != end && g.tok(q + 1) != k::COMMA {
            malformed(g, p, end);
        }
        q += 2;
    }
    placed(g, p, end, ADTS | TYPE);
    if !stays(g, end, p) {
        return;
    }
    let mut dumps = g.dumps.lock().unwrap();
    if !dumps.contains(&(p, item(g, end))) {
        dumps.push((p, item(g, end)));
    }
}
/// Where the item begins after the attribute that ends before `end`, behind other attributes.
fn item(g: &G, end: u32) -> u32 {
    let mut q = end + 1;
    while g.tok(q) == k::HASH && g.tok(q + 1).kind() == k::LB {
        q += 2 + g.tok(q + 1).payload();
    }
    q
}
/// Answers each `#[rustc_dump_layout(..)]`: these are errors. All opaque types are known by now.
#[cold]
pub fn layouts(g: &G) -> Vec<CompileError> {
    let mut errors = vec![];
    for (p, item) in g.dumps.lock().unwrap().iter() {
        let end = p + 1 + g.tok(p + 1).payload();
        for q in (p + 2..end).filter(|q| g.tok(*q) != k::COMMA) {
            let old = show(true);
            let answer = guard(|| layout(g, *item, g.name(g.tok(q).payload())));
            show(old);
            errors.push(match answer {
                Ok(msg) => CompileError::new(*item, msg),
                Err(e) if e.tok == 0 => CompileError { tok: *item, ..e },
                Err(e) => e,
            });
        }
    }
    errors
}
/// What `#[rustc_dump_layout(what)]` says of the item at `q`.
fn layout(g: &G, q: u32, what: &str) -> String {
    let Some((ty, generic)) = type_of(g, q) else {
        return "unsupported: the layout of this type".into();
    };
    if generic && ty.wrapping_sub(t::PARAM0) >= t::NPARAM {
        return "unsupported: the layout of a type with parameters".into();
    }
    if generic {
        return format!("the type `{}` does not have a fixed layout", g.tyname(ty));
    }
    let ty = g.subst(ty, &[]);
    let l = g.layout(ty);
    let (size, align) = (format!("size: Size({} bytes)", l.size), format!("align: Align({} bytes)", 1u64 << l.lg));
    match what {
        "size" => size,
        "align" => align,
        "debug" => format!("layout_of({}) = Layout {{ {size}, {align}, .. }}", g.tyname(ty)),
        _ => format!("unsupported: `{what}` of a layout"),
    }
}
/// The type that the item at `q` defines or stands for, and if it has parameters.
fn type_of(g: &G, mut q: u32) -> Option<(Ty, bool)> {
    if g.tok(q) == kw(s::PUB) {
        q += 1;
        if g.tok(q).kind() == k::LP {
            q += g.tok(q).payload() + 1;
        }
    }
    // `Adt::tok` is behind the name, `Alias::tok` behind the `=`.
    let behind = q + 2;
    if g.tok(q) == kw(s::TYPE) {
        let mut q = if g.tok(behind) == k::LT {
            g.skip_angles(behind)
        } else {
            behind
        };
        while g.tok(q) != k::EQ {
            if matches!(g.tok(q), k::SEMI | k::EOF) {
                return None;
            }
            q += 1;
        }
        let a = (g.base.aliases as usize..g.aliases.len())
            .map(|i| &g.aliases[i])
            .find(|a| a.tok == q + 1)?;
        return Some((a.ty, a.np != 0));
    }
    let a = (g.base.adts as usize..g.adts.len())
        .map(|i| &g.adts[i])
        .find(|a| a.tok == behind)?;
    Some((a.ty, a.np != 0))
}
