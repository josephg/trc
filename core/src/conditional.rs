//! `[const] Trait` holds where the item itself is `const`, so only the header of such an item may ask for it.
//!
//! rustc: `disallow_tilde_const` in `ast_validation.rs`.
use crate::around;
use crate::attr;
use crate::fail::{CompileError, Labelled, Remark};
use crate::glob::*;
use crate::keys::*;
use crate::lex::*;
use crate::marks::Extent;
use crate::unstable::Feature;

/// The errors in what this crate declares.
pub fn misplaced(g: &G) -> Vec<CompileError> {
    // Without the feature the mark itself is told.
    if !g.feat(Feature::ConstTraitImpl) {
        return vec![];
    }
    let mut found = vec![];
    // `from`: where the bounds of an item may begin.
    let mut look = |from: u32, why: &str| {
        // The place of a list says beside that whether there is a `const` in it.
        let from = from & !GC;
        for at in marks_behind(g, from) {
            let item = Labelled { tok: attr::head_of(g, from - 1), extent: Extent::Item, label: String::new() };
            let note = Remark { level: "note", text: why.into(), places: vec![item], ..Remark::default() };
            found.push(CompileError::new(at, "`[const]` is not allowed here").marking(Extent::Group).remark(note));
        }
    };
    for id in g.own_traits().filter(|&id| !g.traits[id].konst) {
        let t = &g.traits[id];
        look(if t.lt != 0 { t.lt } else { t.tok }, "this trait is not `const`, so it cannot have `[const]` trait bounds");
        for i in 0..t.nt {
            let why = "associated types in non-`const` traits cannot have `[const]` trait bounds";
            look(g.atys[t.t0.nth(i)].tok, why)
        }
    }
    for im in g.impls.slice(ImplId::new(0), g.impls.len()).iter().filter(|im| !im.konst && im.gt != 0) {
        look(
            im.gt,
            if im.for_tok == 0 {
                "inherent impls cannot have `[const]` trait bounds"
            } else {
                "this impl is not `const`, so it cannot have `[const]` trait bounds"
            },
        )
    }
    for (id, a) in g.own_adts().map(|id| (id, &g.adts[id])).filter(|(_, a)| a.tok != 0) {
        let what = match () {
            _ if a.is_enum() => "enums",
            _ if g.is_union(g.own_type(id)) => "unions",
            _ => "structs",
        };
        look(if a.gt != 0 { a.gt } else { a.tok }, &format!("{what} cannot have `[const]` trait bounds"))
    }
    let is_in_const = |f: &Func| match f.home.get() {
        Home::Trait(id) => g.traits[id].konst,
        Home::Impl(id) => g.timpls[id].konst,
        Home::Own => false,
    };
    for f in around::own_fns(g).filter(|f| !f.konst) {
        if let Some(name) = around::name_of(g, f).filter(|_| !is_in_const(f)) {
            look(name + 1, "this function is not `const`, so it cannot have `[const]` trait bounds")
        }
    }
    found
}

/// Each `[const]` from `q` to the body of the item, or its end.
fn marks_behind(g: &G, mut q: u32) -> Vec<u32> {
    let mut marks = vec![];
    while !matches!(g.tok(q).kind(), k::LC | k::SEMI | k::EOF) {
        let is_mark = g.tok(q).kind() == k::LB && g.tok(q + 1) == kw(s::CONST);
        if is_mark && g.tok(q + 2).kind() == k::RB {
            marks.push(q)
        }
        // Parameters may have bounds of their own: `impl [const] A`.
        q = if g.tok(q).kind() == k::LB { g.behind_tree(q) } else { q + 1 };
    }
    marks
}
