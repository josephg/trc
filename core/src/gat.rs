//! Associated types with parameters of their own. Lifetimes are none: `type Item<'a>` is like any other. With types or
//! constants the arguments of the `Tk::Proj` are a pair: those of the trait, and a tuple of the type's own
//! (`G::own_split`). Its parameters come behind those of the trait or impl.
use super::*;
use crate::wording::wrong_count;

/// A type with a lifetime that methods only give away as `Self::Item<'l>` of a `&'l self` must have `where Self: 'a`,
/// as rustc asks; see `check_gat_where_clauses` there. What is not plain from the text is accepted.
#[cold]
pub fn lent_by_self(g: &G, i: TraitId) {
    let t = &g.traits[i];
    // One bound of the trait on a lifetime may give it already.
    let mut q = t.tok;
    while !matches!(g.tok(q).kind(), k::LC | k::EOF) {
        if g.tok(q).kind() == k::LIFE {
            return;
        }
        q += if g.tok(q).kind() == k::LP {
            g.tok(q).payload()
        } else {
            0
        } + 1;
    }
    let (from, to) = (q + 1, q + g.tok(q).payload());
    for a in g.atys.slice(t.t0, t.nt as usize) {
        if a.tok <= from || a.tok >= to || g.tok(a.tok - 1) != k::GT {
            continue;
        }
        let mut q = a.tok - 1;
        while g.tok(q) != k::LT {
            q -= 1;
            if q <= from {
                return;
            }
        }
        let at = q - 1;
        if g.tok(at) != tok(k::IDENT, a.name) {
            continue;
        }
        // The lifetimes come first. With any other on them this is not plain.
        let mut n = 0;
        while g.tok(q + 1).kind() == k::LIFE && matches!(g.tok(q + 2), k::COMMA | k::GT) {
            n += 1;
            q += 2;
        }
        if g.tok(q) != k::GT && g.tok(q + 1) != k::GT {
            continue;
        }
        let end = (a.tok..to).find(|q| g.tok(*q) == k::SEMI).unwrap_or(to);
        if (a.tok..end).any(|q| g.tok(q).kind() == k::LIFE) {
            continue;
        }
        if (0..n).any(|x| lent(g, from, to, at, end, x) == Some(true)) {
            fail(
                at,
                format!(
                    "missing required bound on `{0}`: `where Self: 'a`, as all methods that return it borrow \
                    `self` for as long",
                    g.name(a.name)
                ),
            );
        }
    }
}
/// Do all fns in `q..to` that name the type declared at `at..end` have a `&'l self`, with `'l` as its lifetime number
/// `n`? `None` if that is not known.
#[cold]
fn lent(g: &G, mut q: u32, to: u32, at: u32, end: u32, n: u32) -> Option<bool> {
    let name = g.tok(at);
    let mut all = false;
    while q < to {
        if q == at {
            q = end;
            continue;
        }
        let t = g.tok(q);
        // What is made by a macro, left out or named elsewhere is not looked at.
        if t == k::BANG
            || t == name && g.tok(q - 1) == k::PATH
            || t == k::HASH && g.tok(q + 2).kind() == k::IDENT && g.name(g.tok(q + 2).payload()).starts_with("cfg")
        {
            return None;
        }
        if t.kind() == k::NTO {
            return None;
        }
        if t != kw(s::FN) || g.tok(q + 1).kind() != k::IDENT {
            q += if matches!(t.kind(), k::LP | k::LB | k::LC) {
                t.payload()
            } else {
                0
            } + 1;
            continue;
        }
        if g.tok(q - 1) == kw(s::ASYNC) || g.tok(q - 2) == kw(s::ASYNC) {
            return None;
        }
        let mut p = q + 2;
        if g.tok(p) == k::LT {
            p = g.skip_angles(p);
        }
        if g.tok(p).kind() != k::LP {
            return None;
        }
        let ret = p + g.tok(p).payload() + 1;
        let mut e = ret;
        while !matches!(g.tok(e).kind(), k::SEMI | k::LC) && g.tok(e) != kw(s::WHERE) {
            e += if matches!(g.tok(e).kind(), k::LP | k::LB) {
                g.tok(e).payload()
            } else {
                0
            } + 1;
            if e >= to {
                return None;
            }
        }
        // `&self`, `&'l self`, `&mut self`, `&'l mut self`.
        let mut r = p + 1;
        let mut me = None;
        if g.tok(r) == k::AND {
            r += 1;
            let l = if g.tok(r).kind() == k::LIFE {
                r += 1;
                g.tok(r - 1).payload()
            } else {
                s::UNDERSCORE
            };
            if g.tok(r) == kw(s::MUT) {
                r += 1;
            }
            if g.tok(r) == kw(s::SELF) && matches!(g.tok(r + 1).kind(), k::COMMA | k::RP) && l != s::STATIC {
                me = Some(l);
            }
        }
        let (mut named, mut by_self) = (false, false);
        for q in p..e {
            let t = g.tok(q);
            if t.kind() == k::NTO || t == kw(s::IMPL) || t == kw(s::FOR) || t == kw(s::DYN) {
                return None;
            }
            if t != name || g.tok(q - 1) != k::PATH {
                continue;
            }
            if g.tok(q - 2) != kw(s::SELFTY) || g.tok(q + 1) != k::LT {
                return None;
            }
            named = true;
            let l = q + 2 + 2 * n;
            if (0..n).any(|i| g.tok(q + 2 + 2 * i).kind() != k::LIFE) || g.tok(l).kind() != k::LIFE {
                return None;
            }
            let l = g.tok(l).payload();
            // An elided one is that of `self` only in the result.
            by_self |= me.is_some_and(|m| if l == s::UNDERSCORE { q >= ret } else { m == l });
        }
        if named {
            if !by_self {
                return Some(false);
            }
            all = true;
        }
        q = e;
    }
    Some(all)
}
