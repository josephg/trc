//! `[const]` and `const` before the traits in bounds, of a crate with `const_trait_impl`: does each hold where a
//! constant calls the fn or an impl leans on it? `G::cmarks` has them as the headers are read, each with its token;
//! which of them are about a fn, a trait or an impl shows by where that is.
use super::*;

/// The end of the header that `q` is in.
pub(super) fn end(g: &G, mut q: u32) -> u32 {
    loop {
        let t = g.tok(q);
        match t.kind() {
            k::LC | k::SEMI | k::EOF => return q,
            k::LP | k::LB => q += t.payload(),
            _ => {}
        }
        q += 1;
    }
}
fn trait_head(g: &G, tr: TraitId) -> (u32, u32) {
    let t = &g.traits[tr];
    if t.tok == 0 || tr < g.base.traits {
        (0, 0)
    } else {
        (if t.gt != 0 { t.gt & !GC } else { t.tok }, end(g, t.tok))
    }
}
/// Of the impl that an alias is, the alias; one from a `derive` has none.
fn impl_head(g: &G, im: TImplId) -> (u32, u32) {
    if im < g.base.timpls {
        return (0, 0);
    }
    let x = &g.timpls[im];
    if g.traits[x.tr].is_alias() {
        return trait_head(g, x.tr);
    }
    let mut q = x.tok;
    while g.tok(q) != kw(s::IMPL) {
        if matches!(g.tok(q).kind(), k::SEMI | k::LC | k::RC | k::EOF) {
            return (0, 0);
        }
        q -= 1;
    }
    (q, end(g, q))
}
fn fn_head(g: &G, f: &Func) -> (u32, u32) {
    // The `main` that calls the tests has no header: it is said to be where the crate begins.
    let is_made = matches!(f.code.get(), FnCode::Start(0) | FnCode::Lost);
    if f.sig == 0 || is_made || f.module < g.root.peek() {
        return (0, 0);
    }
    (if f.gt != 0 { f.gt & !GC } else { f.sig }, if f.body() > f.sig { f.body() } else { end(g, f.sig) })
}
fn item_head(g: &G, it: ATyId) -> (u32, u32) {
    let x = &g.atys[it];
    if it < g.base.atys || x.of.peek().is_opaque() {
        (0, 0)
    } else {
        (x.tok, end(g, x.tok))
    }
}

/// Rejects `[const]` where nothing says when it holds: not in a `const fn`, a `const` trait or a `const` impl.
#[cold]
pub fn places(g: &G) {
    let l: Vec<u32> = g.cmarks.lock().unwrap().iter().filter(|m| !m.1).map(|m| m.0).collect();
    if l.is_empty() {
        return;
    }
    let bad = |r: (u32, u32)| {
        if let Some(q) = l.iter().find(|q| r.0 <= **q && **q < r.1) {
            fail(*q, "`[const]` is not allowed here");
        }
    };
    for i in g.own_fns() {
        let f = &g.fns[i];
        if f.derived() || f.module < g.root.peek() {
            continue;
        }
        let by = match f.home.get() {
            Home::Own => false,
            Home::Impl(im) => g.timpls[im].konst,
            Home::Trait(tr) => g.traits[tr].konst,
        };
        if !f.konst && !by {
            bad(fn_head(g, f));
        }
    }
    for i in g.own_traits() {
        let t = &g.traits[i];
        if !t.konst {
            bad(trait_head(g, i));
            for a in t.t0.run(t.nt) {
                bad(item_head(g, a));
            }
        }
    }
}
impl Fx<'_> {
    /// The bounds that say so between the tokens `r`; does each always hold, or if those of the fn around do?
    fn cmarks(&self, r: (u32, u32)) -> Vec<(bool, Bound)> {
        if r.1 == 0 {
            return vec![];
        }
        self.g
            .cmarks
            .lock()
            .unwrap()
            .iter()
            .filter(|m| r.0 <= m.0 && m.0 < r.1)
            .map(|m| (m.1, m.2))
            .collect()
    }
}
