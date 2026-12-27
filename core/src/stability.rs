//! Where an item of a library is written and what its attributes say, above all whether it needs a feature that the
//! crate which names it does not have.
use crate::{attr, glob::*, lex::*, mac::*};

/// Is fn `f` of the library one that the crate of token `p` needs a feature for which it does not have? In the library
/// itself, all may be called.
#[cold]
#[inline(never)]
pub fn is_unstable(g: &G, f: u32, p: u32) -> bool {
    lacks(g, p, fn_attr(g, f, "unstable"))
}
/// The same for constant `c` of a trait.
#[cold]
pub fn unstable_const(g: &G, c: u32, p: u32) -> bool {
    let mut q = g.consts[c as usize].tok;
    if c >= g.base.consts || q == 0 {
        return false;
    }
    while g.tok(q) != kw(s::CONST) {
        q -= 1;
    }
    lacks(g, p, item_attr(g, q, "unstable"))
}
/// Is `x` an item of another crate?
#[inline]
pub fn older(g: &G, x: Def) -> bool {
    let (i, b) = (di(x) as u32, &g.base);
    match dk(x) {
        d::FN => i < b.fns,
        d::MOD => i < *g.staged,
        d::TYPE => i >= t::NPRIM && i < b.tys,
        d::CONST => i < b.consts,
        d::TRAIT => i < b.traits,
        d::ALIAS => i < b.aliases,
        d::CTOR => i < b.adts,
        d::VARIANT => g.variants[i as usize].adt < b.adts,
        _ => false,
    }
}
/// Where item `x` of another crate is: at its keyword, or at the name of a variant.
#[cold]
pub fn def_at(g: &G, x: Def) -> Option<u32> {
    let i = di(x);
    let back = |mut q: u32, w: u32| {
        while q != 0 && g.tok(q) != kw(w) {
            q -= 1;
        }
        q
    };
    let q = match dk(x) {
        d::FN => back(g.fns[i].sig, s::FN),
        d::TYPE => {
            let a = g.adt(i as Ty)?;
            if a.tok == 0 {
                return None;
            }
            attr::name_at(g, a) - 1
        }
        d::VARIANT => {
            let v = &g.variants[i];
            let a = &g.adts[v.adt as usize];
            if a.tok == 0 {
                return None;
            }
            variant_at(g, attr::name_at(g, a), v.name)?
        }
        d::ALIAS => back(g.aliases[i].tok, s::TYPE),
        d::TRAIT => back(g.traits[i].tok, s::TRAIT),
        d::CONST => back(g.consts[i].tok, if g.consts[i].kind == 0 { s::CONST } else { s::STATIC }),
        d::MOD => back(g.modules[i].tok, s::MOD),
        _ => return None,
    };
    (q != 0).then_some(q)
}
/// The attribute `unstable` of item `x` of another crate, or else that of the trait or the file it is in.
#[cold]
fn mark(g: &G, x: Def) -> Option<(u32, u32)> {
    if dk(x) == d::MOD && di(x) as u32 >= g.old.modules {
        if let Some(c) = g.crates.iter().find(|c| c.root == di(x) as u32) {
            return inner_attr(g, c.tok, "unstable");
        }
    }
    let q = def_at(g, x)?;
    let r = item_attr(g, q, "unstable");
    if r.is_some() || dk(x) == d::MOD || item_attr(g, q, "stable").is_some() {
        return r;
    }
    if dk(x) == d::FN {
        if let Some(t) = g.fns[di(x)].of_trait() {
            return mark(g, mkdef(d::TRAIT, t));
        }
    }
    inner_attr(g, file_begin(g, q)?, "unstable")
}
/// The first token of the file that has the one at `q`.
pub fn file_begin(g: &G, q: u32) -> Option<u32> {
    let mut c = g.cut(q)?;
    while c.s > c.file.s {
        c = g.cut(c.base - 1).filter(|b| b.base < c.base && std::ptr::eq(b.file, c.file))?;
    }
    Some(c.base)
}
/// `#![name(..)]` of the file that begins at `q`.
pub fn inner_attr(g: &G, mut q: u32, name: &str) -> Option<(u32, u32)> {
    while g.tok(q) == k::HASH && g.tok(q + 1) == k::BANG && g.tok(q + 2) & 63 == k::LB {
        let end = q + 2 + (g.tok(q + 2) >> 6);
        if g.tok(q + 3) & 63 == k::IDENT && g.name(g.tok(q + 3) >> 6) == name {
            return Some((q + 3, end));
        }
        q = end + 1;
    }
    None
}
/// Where the variant `name` of the enum whose name is at `q` is.
fn variant_at(g: &G, mut q: u32, name: u32) -> Option<u32> {
    while g.tok(q) & 63 != k::LC {
        q += 1;
    }
    let end = q + (g.tok(q) >> 6);
    q += 1;
    while q < end {
        let t = g.tok(q);
        if t == tok(k::IDENT, name) && matches!(g.tok(q - 1) & 63, k::LC | k::COMMA | k::RB) {
            return Some(q);
        }
        q += if opens(t) { t >> 6 } else { 0 } + 1;
    }
    None
}
/// Does item `x` of a library need a feature that the crate of token `p` does not have?
#[cold]
#[inline(never)]
pub fn unstable_item(g: &G, x: Def, p: u32) -> bool {
    lacks(g, p, mark(g, x))
}
/// Did the text of this crate write the token at `q`, not a macro of a library? Those may use what they like.
#[cold]
pub fn by_hand(g: &G, q: u32) -> bool {
    if crate::inside() || g.core.1 == u32::MAX || !g.own(q) {
        return false;
    }
    let mut w = q;
    while w >= crate::load::X0 {
        // A crate of macros has no text here. Its macros may have been given features by `allow_internal_unstable`, as
        // `proc_macro::quote!` has, which is one of the library. What it says is from the call itself is noted as the
        // first token there, and differs from it.
        let c = g.ctx(w);
        if if c != 0 {
            g.sidew((c & !crate::mac::CTX) + 1) & !crate::mac::INNER == 0
        } else {
            g.tok(g.sidew(w)) != g.tok(w)
        } {
            return false;
        }
        w = g.writer(w);
    }
    g.mine(w) && !crate::mac::in_prelude(w)
}
/// The feature that the attribute at `at` names.
fn feature_at(g: &G, at: (u32, u32)) -> String {
    (at.0..at.1).find(|q| g.tok(*q) & 63 == k::STR).map_or(String::new(), |q| {
        String::from_utf8_lossy(&crate::lex::str_bytes(g.lit(g.tok(q) >> 6), 0)).into_owned()
    })
}
/// Rejects the use at `q` of `x`, an item of a library, if it needs a feature that this crate does not have.
#[cold]
#[inline(never)]
pub fn stable(g: &G, x: Def, q: u32) {
    // `core::intrinsics` has rules of its own, see `G::gated`.
    if x == mkdef(d::MOD, *g.intrm) || !by_hand(g, q) {
        return;
    }
    refuse_at(g, mark(g, x), q);
}
/// May item `x` of a library be used by a path through modules that are unstable?
#[cold]
pub fn through(g: &G, x: Def) -> bool {
    def_at(g, x).is_some_and(|q| item_attr(g, q, "rustc_allowed_through_unstable_modules").is_some())
}
/// The fns of trait `tr` of a library of which each impl must have one, by `rustc_must_implement_one_of(a, b)`.
#[cold]
pub fn one_of(g: &G, tr: u32) -> Option<Vec<u32>> {
    let (a, end) = item_attr(g, def_at(g, mkdef(d::TRAIT, tr))?, "rustc_must_implement_one_of")?;
    Some(
        (a + 2..end - 1)
            .filter(|q| g.tok(*q) & 63 == k::IDENT)
            .map(|q| g.tok(q) >> 6)
            .collect(),
    )
}
/// Has fn or constant `x` of a trait of a library a body that only those have who ask for a feature?
#[cold]
pub fn bodiless(g: &G, x: Def, q: u32) -> bool {
    *g.staged > g.old.modules
        && older(g, x)
        && by_hand(g, q)
        && lacks(g, q, def_at(g, x).and_then(|at| item_attr(g, at, "rustc_default_body_unstable")))
}
/// Rejects the use at `q` of what has the attribute `unstable` at `at`, unless this crate has the feature.
#[cold]
pub fn refuse_at(g: &G, at: Option<(u32, u32)>, q: u32) {
    if let Some(a) = at {
        if lacks(g, q, at) {
            fail(q, format!("use of unstable library feature `{}`", feature_at(g, a)));
        }
    }
}
/// Is fn `f` of a library `const` only with a feature that the crate of token `p` does not have?
#[cold]
#[inline(never)]
pub fn const_unstable(g: &G, f: u32, p: u32) -> bool {
    lacks(g, p, fn_attr(g, f, "rustc_const_unstable"))
}
/// Does the crate of token `p` lack the feature that the attribute `unstable` at `at` names?
fn lacks(g: &G, p: u32, at: Option<(u32, u32)>) -> bool {
    let (own, a) = (g.own(p), crate::image::away());
    // What a macro makes has numbers of this run.
    let c = if a != 0 {
        g.crates.iter().find(|c| c.root == a).unwrap_or_else(|| g.crate_at(p))
    } else {
        g.crate_at(p)
    };
    if !own && c.feats & crate::mac::STAGED != 0 {
        return false;
    }
    let Some((q, end)) = at else { return false };
    let on = |x: u32| {
        let n = crate::lex::str_bytes(g.lit(g.tok(x + 2) >> 6), 0);
        if own {
            g.mac.named.lock().unwrap().iter().any(|f| g.name(*f).as_bytes() == n)
        } else {
            c.named.lines().any(|f| f.as_bytes() == n)
        }
    };
    let mut l = (q + 2..end)
        .filter(|x| {
            g.tok(*x) & 63 == k::IDENT
                && matches!(g.name(g.tok(*x) >> 6), "feature" | "implied_by")
                && g.tok(*x + 2) & 63 == k::STR
        })
        .peekable();
    l.peek().is_some() && !l.any(on)
}
/// Where attribute `name` of fn `f` is, and its end.
#[cold]
pub fn fn_attr(g: &G, f: u32, name: &str) -> Option<(u32, u32)> {
    let mut q = g.fns[f as usize].sig;
    // One that is derived has the place of its type: the attributes in front of that, or of the last fn before it, are
    // not its own, and there may be no fn before it at all.
    if q == 0 || g.fns[f as usize].derived() {
        return None;
    }
    while g.tok(q) != kw(s::FN) {
        q -= 1;
    }
    item_attr(g, q, name)
}
/// The same for the item whose keyword is at `q`.
#[cold]
pub fn item_attr(g: &G, q: u32, name: &str) -> Option<(u32, u32)> {
    find_attr(g, q, |a| g.tok(a) & 63 == k::IDENT && g.name(g.tok(a) >> 6) == name)
}
/// The same for a path that ends in `name`, as `::core::prelude::v1::derive`.
pub fn item_attr_path(g: &G, q: u32, name: &str) -> Option<(u32, u32)> {
    find_attr(g, q, |mut a| {
        while g.tok(a) == k::PATH || g.tok(a + 1) == k::PATH {
            a += 1;
        }
        g.tok(a) & 63 == k::IDENT && g.name(g.tok(a) >> 6) == name
    })
}
/// The attribute of the item at `q` for whose first token `is` holds, and its end.
fn find_attr(g: &G, mut q: u32, is: impl Fn(u32) -> bool) -> Option<(u32, u32)> {
    let head = |t: u32| {
        t & 63 == k::STR || t & 63 == k::KW && matches!(t >> 6, s::EXTERN | s::UNSAFE | s::CONST | s::ASYNC | s::PUB)
    };
    loop {
        if head(g.tok(q - 1)) {
            q -= 1;
            continue;
        }
        // `pub(crate)`
        if g.tok(q - 1) & 63 != k::RP {
            break;
        }
        let mut a = q - 2;
        while a > 1 && !matches!(g.tok(a) & 63, k::LP | k::SEMI | k::RC) {
            a -= 1;
        }
        if g.tok(a) & 63 != k::LP || g.tok(a - 1) != kw(s::PUB) {
            break;
        }
        q = a - 1;
    }
    while g.tok(q - 1) & 63 == k::RB {
        let (end, mut d) = (q - 1, 0);
        loop {
            q -= 1;
            match g.tok(q) & 63 {
                k::RB => d += 1,
                k::LB => d -= 1,
                _ => {}
            }
            if d == 0 {
                break;
            }
        }
        if g.tok(q - 1) != k::HASH {
            return None;
        }
        if is(q + 1) {
            return Some((q + 1, end));
        }
        q -= 1;
    }
    None
}
