//! Where a type must have a size, and has none or may have none: in the heads and signatures of items.
use super::*;

/// What `t` ends in: a tuple or struct has no size if its last field has none.
fn last_of(g: &G, mut t: Ty) -> Ty {
    loop {
        if mods(t) != 0 {
            return t::UNIT;
        }
        if t.is_prim() {
            return t;
        }
        if let Some(Tk::Tuple(first)) = g.itself(t) {
            if first.len() == 0 {
                return t::UNIT;
            }
            t = *g.list(first).last().unwrap();
            continue;
        }
        match g.tail_type(t) {
            t::UNIT => return t,
            tail => t = tail,
        }
    }
}

/// Where struct `adt` is applied to the parameter `arg` in the head of the item whose name, or `(`, is at `tk`.
#[cold]
fn application(g: &G, tk: u32, adt: AdtId, arg: Ty) -> Option<u32> {
    let name = name_of(g, arg, tk);
    in_head(g, tk, |q| is_application(g, q, adt, &name))
}

fn name_of(g: &G, ty: Ty, tk: u32) -> String {
    crate::wording::with_names(g, &g.tyname(ty), tk)
}

/// The first token of the head of the item with `tk` in it that `is_it`.
#[cold]
fn in_head(g: &G, tk: u32, is_it: impl Fn(u32) -> bool) -> Option<u32> {
    let is_item = |q: &u32| {
        let items = [s::FN, s::STRUCT, s::ENUM, s::TRAIT, s::IMPL, s::TYPE, s::CONST];
        items.iter().any(|word| g.tok(*q) == kw(*word))
    };
    let from = (tk.saturating_sub(1000)..tk).rev().find(is_item)?;
    (from..cond::end(g, tk)).find(|q| is_it(*q))
}

/// Is `(.., name, ..)` at `q`, a tuple of which `name` is not the last part?
#[cold]
fn is_tuple(g: &G, q: u32, name: &str) -> bool {
    let end = q + g.tok(q).payload();
    g.tok(q).kind() == k::LP
        && crate::spans::list(g, q + 1, end)
            .iter()
            .any(|p| g.tok(*p + 1) == k::COMMA && *p + 2 < end && g.tok_text(g.tok(*p)) == name)
}

/// Is `S<.., name, ..>` of struct `adt` at `q`?
#[cold]
pub fn is_application(g: &G, q: u32, adt: AdtId, name: &str) -> bool {
    let is_name = g.tok(q).kind() == k::IDENT && g.tok(q).payload() == g.adts[adt].name;
    if !is_name || g.tok(q + 1) != k::LT {
        return false;
    }
    let end = g.skip_angles(q + 1) - 1;
    let is_arg = |p: &u32| (*p + 1 == end || g.tok(*p + 1) == k::COMMA) && g.tok_text(g.tok(*p)) == name;
    crate::spans::list(g, q + 2, end).iter().any(is_arg)
}

/// Of which struct in `ty` is `Self` an argument that needs a size?
#[cold]
pub fn needs_self(g: &G, ty: Ty) -> Option<AdtId> {
    match g.kind(ty) {
        Tk::App(adt, first) => {
            let args = g.list(first);
            let is_own = |(i, arg): (usize, &Ty)| *arg == t::PARAM0 && !relaxed(g, adt, i as u32);
            if args.iter().enumerate().any(is_own) {
                return Some(adt);
            }
            args.iter().find_map(|arg| needs_self(g, *arg))
        }
        Tk::Dyn(_, args, _) | Tk::FnPtr(args, _) => g.tuple_of(args).iter().find_map(|arg| needs_self(g, *arg)),
        Tk::Tuple(..) => g.tuple_of(ty.base()).iter().find_map(|arg| needs_self(g, *arg)),
        Tk::Array(inner, _) | Tk::Slice(inner) | Tk::Ptr(inner) => needs_self(g, inner),
        _ => None,
    }
}

