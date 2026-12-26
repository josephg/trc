//! What the text says of who may do what: `pub(in ..)`, `impl(..) trait`, `final fn`.
use crate::{attr, glob::*, lex::*, mac::*};

/// The module that the path of a `pub(in ..)` or `pub(super)` at `q` in module `m` names: one of those around it.
pub fn within(g: &G, m: u32, mut q: u32) -> u32 {
    if g.tok(q) == kw(s::SUPER) && g.tok(q + 1) != k::PATH && g.real(m) != *g.root {
        return g.real(g.modules[g.real(m) as usize].parent);
    }
    let mut up = vec![g.real(m)];
    while *up.last().unwrap() != *g.root {
        up.push(g.real(g.modules[*up.last().unwrap() as usize].parent));
    }
    let mut i = match g.tok(q) >> 6 {
        s::CRATE => up.len() - 1,
        s::SELF => 0,
        s::SUPER => 1,
        _ if g.is_root(g.tok(q)) => up.len() - 1,
        _ if g.e15.0 => up.len(),
        _ => fail(q, "relative paths are not supported in visibilities"),
    };
    let mut rel = i == up.len();
    if rel {
        i -= 1;
    }
    while std::mem::take(&mut rel)
        || g.tok(q + 1) == k::PATH && {
            q += 2;
            true
        }
    {
        let sym = g.tok(q) >> 6;
        if sym == s::SUPER {
            i += 1;
            continue;
        }
        if i >= up.len() {
            fail(q, NOTAROUND);
        }
        // The name may be an import. Those are not resolved yet, so the first module inwards of this name is taken, and
        // looked at again in `within_check`.
        let Some(j) = up[..i].iter().rposition(|m| g.modules[*m as usize].name == sym) else {
            fail(q, NOTAROUND)
        };
        if j + 1 != i {
            g.vispaths.lock().unwrap().push((q, up[i], up[j]));
        }
        i = j;
    }
    up.get(i)
        .copied()
        .unwrap_or_else(|| fail(q, "there are too many leading `super` keywords"))
}

const NOTAROUND: &str = "visibilities can only be restricted to ancestor modules";
/// Were the guesses of `within` right?
pub fn within_check(g: &G) {
    let mut l = std::mem::take(&mut *g.vispaths.lock().unwrap());
    l.sort_by_key(|x| g.order(x.0));
    for (q, m, r) in l {
        if g.lookup(m, g.tok(q) >> 6, 0) != mkdef(d::MOD, r) {
            fail(q, NOTAROUND);
        }
    }
    // Where the traits may be implemented is also a path.
    if g.feat(IMPLR) {
        for t in g.base.traits as usize..g.traits.len() {
            may_impl(g, &g.traits[t], *g.root);
        }
    }
}

/// May module `m` implement trait `t` of this crate? `impl(in a::b) trait`.
pub fn may_impl(g: &G, t: &Trait, m: u32) -> bool {
    let mut q = t.tok;
    while g.tok(q) != kw(s::TRAIT) {
        q -= 1;
    }
    while matches!(g.tok(q - 1), x if x == kw(s::UNSAFE) || x == kw(s::CONST) || x == tok(k::IDENT, s::AUTO)) {
        q -= 1;
    }
    if g.tok(q - 1) != k::RP {
        return true;
    }
    let mut a = q - 2;
    while g.tok(a) & 63 != k::LP {
        a -= 1;
    }
    if g.tok(a - 1) != kw(s::IMPL) {
        return true;
    }
    a += 1;
    let of = if g.tok(a) == kw(s::CRATE) || g.is_root(g.tok(a)) {
        *g.root
    } else {
        within(g, t.module, a + (g.tok(a) == kw(s::IN)) as u32)
    };
    g.sees(of, g.real(m))
}
/// Is the fn of a trait whose parameters are at `sig` a `final fn`?
pub fn is_final(g: &G, sig: u32) -> bool {
    // The compiler's own have no text.
    if sig == 0 {
        return false;
    }
    let mut q = sig;
    while g.tok(q) != kw(s::FN) {
        q -= 1;
    }
    while matches!(g.tok(q - 1) & 63, k::STR) || matches!(g.tok(q - 1), x if x == kw(s::EXTERN) || x == kw(s::UNSAFE)) {
        q -= 1;
    }
    g.tok(q - 1) == kw(s::FINAL)
}
/// Moves past the visibility at `*q`, also in the text of another crate, where `vis_at` would look for the modules of
/// this one.
pub fn past_vis(g: &G, q: &mut u32) {
    if g.tok(*q) != kw(s::PUB) {
        return;
    }
    *q += 1;
    let (t, x) = (g.tok(*q), g.tok(*q + 1));
    if t & 63 == k::LP
        && (x == kw(s::IN)
            || t >> 6 == 2 && (x == kw(s::CRATE) || x == kw(s::SELF) || x == kw(s::SUPER) || crate::mac::dollar(x)))
    {
        *q += (t >> 6) + 1;
    }
}
/// The visibility at `*q` of something in module `m`, and moves past it.
pub fn vis_at(g: &G, m: u32, q: &mut u32) -> u32 {
    // What a `macro` makes in a block is seen there only: outside its tokens are elsewhere.
    if g.tok(*q) != kw(s::PUB) {
        return if g.modules[m as usize].block && g.site(*q, m) != m {
            m
        } else {
            g.real(m)
        };
    }
    *q += 1;
    let t = g.tok(*q);
    if t & 63 != k::LP {
        return 0;
    }
    // `pub (T)` in a tuple struct is not a restriction.
    let (a, one) = (*q + 1, t >> 6 == 2);
    let r = match g.tok(a) {
        x if (x == kw(s::CRATE) || g.is_root(x)) && one => *g.root,
        x if x == kw(s::SELF) && one => g.real(m),
        x if x == kw(s::SUPER) && one => within(g, m, a),
        x if x == kw(s::IN) => within(g, m, a + 1),
        _ => return 0,
    };
    *q += (g.tok(*q) >> 6) + 1;
    r
}
/// Where the constructor of a tuple or unit struct is visible: where the struct and all of its fields are.
pub fn ctor_vis(g: &G, a: &Adt) -> u32 {
    let mut v = if a.der & attr::OPEN != 0 {
        g.narrower(a.vis, *g.root)
    } else {
        a.vis
    };
    if a.kind != 1 {
        return v;
    }
    let (mut p, end) = (a.tok + 1, a.tok + (g.tok(a.tok) >> 6));
    loop {
        p = g.present(p, end, |q| g.skip_field(q, end));
        if p >= end || v == a.module {
            return v;
        }
        v = g.narrower(v, vis_at(g, a.module, &mut p));
        p = g.skip_field(p, end);
    }
}
