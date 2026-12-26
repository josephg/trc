//! Impls that are for the same type: errors, but for specialization, where one goes before the other.
use crate::{
    decls::has_init,
    fx,
    glob::{self, *},
    lex, lint, mac,
    structs::same_bounds,
};
use std::sync::atomic::Ordering::*;

/// Rejects impls of one trait that could apply to the same type.
impl G {
    /// Of the head of the impl whose type is at `tok`: 1 there are lifetimes in what it is for, 2 `'static` is
    /// anywhere, 4 a type parameter is bounded by one.
    pub fn head_lifes(&self, tok: u32) -> u8 {
        let life = |q: u32| self.tok(q) & 63 == lex::k::LIFE;
        let mut p = tok;
        while p > 0 && self.tok(p) != lex::kw(lex::s::IMPL) {
            p -= 1;
        }
        let (mut r, mut param) = (0, false);
        while !matches!(self.tok(p) & 63, lex::k::LC | lex::k::SEMI | lex::k::EOF) {
            if self.tok(p) == lex::k::COLON {
                param = !life(p - 1);
            }
            if matches!(self.tok(p), lex::k::COMMA | lex::k::LT) {
                param = false;
            }
            if life(p) {
                r |= (p >= tok) as u8
                    | ((self.tok(p) >> 6 == lex::s::STATIC) as u8) << 1
                    | ((param && matches!(self.tok(p - 1), lex::k::COLON | lex::k::PLUS)) as u8) << 2;
            }
            p += 1;
        }
        r
    }
    /// Is the impl whose type is at `tok` for something called with a reference of any lifetime, as `&dyn Fn(&A)`?
    #[cold]
    fn takes_any_life(&self, tok: u32) -> bool {
        use lex::k;
        let mut p = tok;
        while !matches!(self.tok(p) & 63, k::LC | k::SEMI | k::EOF) && self.tok(p) != lex::kw(lex::s::WHERE) {
            let called = self.tok(p) == lex::kw(lex::s::FN)
                || self.tok(p) & 63 == k::IDENT && matches!(self.name(self.tok(p) >> 6), "Fn" | "FnMut" | "FnOnce");
            if called && self.tok(p + 1) & 63 == k::LP {
                return (p + 2..p + 1 + (self.tok(p + 1) >> 6))
                    .any(|q| matches!(self.tok(q), k::AND | k::ANDAND) && self.tok(q + 1) & 63 != k::LIFE);
            }
            p += 1;
        }
        false
    }
}

/// `Fx::denied`, by impls that ask for no lifetime: whether `impl<'a, T: 'a> !Tr for &'a T` is for all `&T` is not
/// known.
#[cold]
fn denied_for_all(g: &'static G, fx: &mut fx::Fx, a: &TImpl, b: &TImpl) -> bool {
    fx.denied(a, b)
        && !(g.base.timpls as usize..g.timpls.len()).any(|i| g.timpls[i].neg && g.head_lifes(g.timpls[i].tok) & 4 != 0)
}

pub fn overlaps(g: &'static G, fx: &mut fx::Fx) {
    let head = |x: &TImpl| g.head(g.trargs(x.tr, &x.args)[0]);
    let spec = g.feat(mac::SPECIAL);
    let mut specs = vec![];
    let test = |fx: &mut fx::Fx, specs: &mut Vec<(usize, usize)>, i: usize, j: usize| {
        let (a, b) = (g.timpls[i], g.timpls[j]);
        if fx.conflict(&a, &b) {
            if g.traits[a.tr as usize].spec & 4 != 0 && !a.neg && !b.neg {
                // The same but for lifetimes: which one is meant cannot be told. Nor by us which ones differ.
                if a.args == b.args && a.nb == 0 && b.nb == 0 && g.head_lifes(a.tok) & g.head_lifes(b.tok) & 1 != 0 {
                    fail(
                        a.tok.min(b.tok),
                        format!(
                            "type annotations needed: cannot satisfy `{}: {}`",
                            g.tyname(g.trargs(a.tr, &a.args)[0]),
                            g.name(g.traits[a.tr as usize].name)
                        ),
                    );
                }
                return;
            }
            if spec && a.neg == b.neg {
                let (x, y) = (fx.specializes(&a, &b), fx.specializes(&b, &a));
                let old = |i| i < g.base.timpls as usize; // all of core's are taken for const
                if x != y {
                    if x {
                        g.no_circle(&a, &b);
                    } else {
                        g.no_circle(&b, &a);
                    }
                }
                if x != y
                    && (if x {
                        a.konst || !b.konst || old(j)
                    } else {
                        b.konst || !a.konst || old(i)
                    })
                {
                    specs.push(if x { (i, j) } else { (j, i) });
                    return;
                }
            }
            if fx.denied(&a, &b) {
                return;
            }
            // `&dyn Fn(A)` is for no `&dyn Fn(&u8)`, in which the lifetime is any. As types have none, that is one of
            // the first here; so the other goes before it.
            let (x, y) = (g.takes_any_life(a.tok), g.takes_any_life(b.tok));
            let mut fits = |p: &TImpl, t: &TImpl| fx.holds_all_of(p, t);
            let (at, told) = {
                let l = &g.timpls[i.max(j)];
                (l.tok, || {
                    format!(
                        "conflicting implementations of trait `{}` for type `{}`",
                        g.name(g.traits[a.tr as usize].name),
                        g.tyname(g.trargs(a.tr, &l.args)[0])
                    )
                })
            };
            if x != y && !a.neg && !b.neg && if x { fits(&b, &a) } else { fits(&a, &b) } {
                let (c, p) = if x { (i, j) } else { (j, i) };
                if g.timpls[c].par == 0 {
                    g.timpls.at(c).par = p as u32 + 1;
                }
                // Who asks for it is looked at later.
                g.lint.note(at, lint::l::coherence_leak_check, told());
                return;
            }
            fail(at, told());
        } else if g.traits[a.tr as usize].spec & 4 == 0 && fx.near(&a, &b) && !denied_for_all(g, fx, &a, &b) {
            // rustc only warns: types that bind other lifetimes are different ones.
            let l = &g.timpls[i.max(j)];
            g.lint.note(
                l.tok,
                lint::l::coherence_leak_check,
                format!(
                    "conflicting implementations of trait `{}` for type `{}`",
                    g.name(g.traits[a.tr as usize].name),
                    g.tyname(g.trargs(a.tr, &l.args)[0])
                ),
            );
        }
    };
    let many = (g.base.timpls as usize..g.timpls.len())
        .filter(|i| head(&g.timpls[*i]) == ANY)
        .nth(g.crowds.limits.1 as usize)
        .is_some();
    for i in g.base.timpls as usize..g.timpls.len() {
        let a = g.timpls[i];
        if a.part {
            continue;
        }
        if a.neg {
            if !g.is_auto(a.tr) {
                // In no list. Core has `impl<T: ?Sized> !Clone for &mut T`.
                if a.tr <= CLONE
                    && mods(a.args) != 0
                    && (a.tr == CLONE || g.deref(a.args).0 != MUTREF)
                    && !g.in_core(*g.root)
                {
                    fail(
                        a.tok,
                        format!("conflicting implementations of trait `{}`", g.name(g.traits[a.tr as usize].name)),
                    );
                }
                for j in 0..g.timpls.len() {
                    let b = g.timpls[j];
                    if j != i
                        && b.tr == a.tr
                        && (if b.neg {
                            j < i && a.args == b.args
                        } else {
                            fx.conflict(&a, &b) && !fx.denied(&a, &b)
                        })
                    {
                        fail(
                            if b.neg { a.tok } else { g.timpls[i.max(j)].tok },
                            format!("conflicting implementations of trait `{}`", g.name(g.traits[a.tr as usize].name)),
                        );
                    }
                }
                continue;
            }
            if let (0, Tk::Struct(d) | Tk::Enum(d) | Tk::App(d, ..)) = (mods(a.args), g.tys[(a.args & BASE) as usize]) {
                same_bounds(g, fx, &g.adts[d as usize], &a);
            }
        }
        // The library says of `&T` that it is no `DerefMut`, also for a `T` from here.
        let me = g.trargs(a.tr, &a.args)[0];
        if !a.neg && a.tr < g.base.traits && (mods(me) != 0 || g.is_box(me)) {
            for j in 0..g.base.timpls as usize {
                let b = g.timpls[j];
                if b.neg && b.tr == a.tr && !g.is_auto(a.tr) && fx.conflict(&a, &b) {
                    fail(
                        a.tok,
                        format!(
                            "found both positive and negative implementation of trait `{}` for type `{}`",
                            g.name(g.traits[a.tr as usize].name),
                            g.tyname(me)
                        ),
                    );
                }
            }
        }
        let one = |fx: &mut fx::Fx, specs: &mut Vec<(usize, usize)>, j: usize| {
            if !g.timpls[j].part {
                test(fx, specs, i, j)
            }
        };
        let mut l = g.rivals(i, many);
        while let Some((c, _)) = l.next(g) {
            one(fx, &mut specs, c as usize - 1);
        }
        // An associated type may be any type.
        if g.is_proj(head(&a)) && !a.neg {
            for j in 0..g.timpls.len() {
                let b = g.timpls[j];
                if j != i && b.tr == a.tr && !b.neg {
                    one(fx, &mut specs, j);
                }
            }
        }
        // Those for all types in this crate test this one; those of other crates do not.
        if g.base.timpls != 0 && head(&a) != ANY {
            let mut c = g.names.get(TROWN | a.tr, HEAD | ANY).val;
            while c != 0 {
                if c <= g.base.timpls {
                    one(fx, &mut specs, c as usize - 1);
                }
                c = g.timpls[c as usize - 1].next;
            }
        }
    }
    // `default impl`s are in no list.
    if spec {
        for i in (0..g.timpls.len()).filter(|i| g.timpls[*i].part) {
            for j in 0..g.timpls.len() {
                let b = g.timpls[j];
                if j != i
                    && b.tr == g.timpls[i].tr
                    && !b.neg
                    && (!b.part || j < i)
                    && i.max(j) >= g.base.timpls as usize
                {
                    test(fx, &mut specs, i, j);
                }
            }
        }
    }
    if spec {
        inherit(g, &specs);
    }
    if spec && !g.feat(mac::SPECALL) {
        for i in g.base.timpls as usize..g.timpls.len() {
            let a = g.timpls[i];
            if !a.neg && g.traits[a.tr as usize].spec & 4 == 0 && (a.par != 0 || g.traits[a.tr as usize].spec & 3 == 2)
            {
                fx.applies_always(&a);
            }
        }
    }
    if !spec && g.mac.feats.load(Relaxed) & mac::RUSTC != 0 {
        for i in g.base.timpls as usize..g.timpls.len() {
            let a = &g.timpls[i];
            if g.traits[a.tr as usize].spec & 3 == 2 {
                fail(a.tok, "implementing `rustc_specialization_trait` traits is unstable");
            }
        }
    }
}

/// Notes which impl each specializes: `l` has all pairs. Of the impls that one specializes each specializes the next,
/// as they overlap there. Then checks what the impls of this crate lack or replace, now that it is known what they
/// inherit.
#[cold]
fn inherit(g: &'static G, l: &[(usize, usize)]) {
    let above = |c: usize| {
        let (mut n, mut p) = (l.iter().filter(|x| x.0 == c).count(), g.timpls[c].par);
        while p != 0 {
            n += 1;
            p = g.timpls[p as usize - 1].par;
        }
        n
    };
    let near: Vec<_> = l.iter().map(|&(c, p)| (c, above(p), p)).collect();
    for &(c, n, p) in &near {
        if near.iter().all(|x| x.0 != c || x.1 <= n) {
            g.timpls.at(c).par = p as u32 + 1;
        }
    }
    for i in g.base.timpls as usize..g.timpls.len() {
        let im = g.timpls[i];
        if im.neg || im.items as usize + 1 > g.iitems.len() {
            continue;
        }
        let t = g.traits[im.tr as usize];
        if im.tr <= CLONE && !g.by_hand(im.tr, im.args) {
            continue;
        }
        for k in 0..t.nf + t.nc + t.nt {
            let up = if im.par != 0 { g.climb(im.par, k) } else { (0, 0) };
            let (name, given) = if k < t.nf {
                let f = &g.fns[(t.f0 + k) as usize];
                (f.name, f.body != 0)
            } else if k < t.nf + t.nc {
                let c = &g.consts[(t.c0 + k - t.nf) as usize];
                (c.name, has_init(g, c.tok))
            } else {
                let n = g.atys[(t.t0 + k - t.nf - t.nc) as usize].name;
                (n, n == lex::s::IMPL)
            };
            // What the impl right above leaves out is final as well.
            if g.iitems[(im.items + k) as usize] == 0 && up.1 == 0 && k >= t.nf + t.nc && !im.part {
                g.iitems
                    .set((im.items + k) as usize, g.default_type(t.t0 + k - t.nf - t.nc, im.args, im.np));
            }
            if g.iitems[(im.items + k) as usize] == 0 {
                if !given && up.1 == 0 && !im.part && !g.skips(&im, k) {
                    fail(im.tok, format!("not all trait items implemented, missing: `{}`", g.name(name)));
                }
            } else if im.par != 0 && !g.is_default(&g.timpls[im.par as usize - 1], k) {
                let v = g.iitems[(im.items + k) as usize];
                fail(
                    if k < t.nf {
                        g.fns[di(v)].sig
                    } else if k < t.nf + t.nc {
                        g.consts[di(v)].tok
                    } else {
                        im.tok
                    },
                    format!(
                        "`{}` specializes an item from a parent `impl`, but that item is not marked `default`",
                        g.name(name)
                    ),
                );
            }
        }
    }
}

/// Items of one name on one type are fine if they are for different arguments. Which of them got into the table first
/// depends on the threads, so nothing may depend on the order of the lists made here. The result: items for types that
/// overlap unless the bounds of one of the impls rule it out, see `twins`; and the name.
pub fn cands(g: &'static G, fx: &mut fx::Fx, clash: &[(Ty, u32, Def)]) -> Vec<(Def, Def, u32)> {
    let mut twins = vec![];
    let mut bad = ((u32::MAX, "", u32::MAX), String::new(), NONE);
    for &(owner, n, x) in clash {
        let old = g.names.get(TYOWN | owner, n).val;
        // A variant hides all others of its name.
        if dk(old) == d::VARIANT {
            continue;
        }
        let mut c = if dk(old) == d::CANDS {
            di(old) as u32
        } else {
            let c = g.cands.push(Cand { def: old, next: 0 });
            g.names.set(TYOWN | owner, n, 1, mkdef(d::CANDS, c));
            c
        };
        let of = |x: Def| match dk(x) {
            d::FN => {
                let f = &g.fns[di(x)];
                ((f.self_ty, f.igt), f.sig)
            }
            d::CONST => {
                let c = &g.consts[di(x)];
                ((c.self_ty, c.igt), c.tok)
            }
            _ => ((owner, 0), 1),
        };
        let (ty, tok) = of(x);
        loop {
            let Cand { def, next } = g.cands[c as usize];
            let o = of(def);
            if fx.overlap_sized(o.0, ty) {
                if [def, x].iter().any(|x| {
                    dk(*x) == d::FN && g.fns[di(*x)].nib != 0 || dk(*x) == d::CONST && g.consts[di(*x)].nb != 0
                }) {
                    twins.push((def, x, n));
                    if next == 0 {
                        break;
                    }
                    c = next - 1;
                    continue;
                }
                let q = which(g, o.1, tok);
                bad = bad.min((g.order(q), format!("duplicate definitions with name `{}`", g.name(n)), q));
            }
            if next == 0 {
                break;
            }
            c = next - 1;
        }
        g.cands.at(c as usize).next = g.cands.push(Cand { def: x, next: 0 }) + 1;
    }
    if bad.2 != NONE {
        fail(bad.2, bad.1);
    }
    twins
}

/// Of two items with one name whose names end at `a` and `b`: the later one if both are in one impl, else the earlier
/// one, as rustc does.
#[cold]
pub fn which(g: &G, a: u32, b: u32) -> u32 {
    let mut q = a.min(b);
    while q < a.max(b) && !matches!(g.tok(q) & 63, lex::k::RC | lex::k::EOF) {
        q += if mac::opens(g.tok(q)) { g.tok(q) >> 6 } else { 0 } + 1;
    }
    let l = [a, b].map(|t| g.srcpos(t - 1)); // the name, if it is not generic
    if q >= a.max(b) {
        l.into_iter().max_by_key(|q| g.order(*q)).unwrap()
    } else {
        l.into_iter().min_by_key(|q| way(g, *q)).unwrap()
    }
}

/// The places of the `mod x;` that lead from the root to the file of `q`, then `q`: this sorts places as they are read,
/// files in the place of their `mod x;`.
#[cold]
fn way(g: &G, q: u32) -> Vec<u32> {
    let mut l = vec![q];
    let mut file = g.cut(q).map(|c| c.file);
    while let Some(f) = file {
        if f.at == 0 {
            break;
        }
        l.push(f.at);
        file = f.up;
    }
    l.reverse();
    l
}

/// Where the second `type n` is in the impl whose type is at `p`.
#[cold]
pub fn twice_at(g: &G, p: u32, n: u32) -> u32 {
    let is = |q: &u32| g.tok(*q) == lex::tok(lex::k::IDENT, n) && g.tok(q - 1) == lex::kw(lex::s::TYPE);
    (p..p + 100_000)
        .take_while(|q| g.tok(*q) & 63 != lex::k::EOF)
        .filter(is)
        .nth(1)
        .unwrap_or(p)
}

/// Do the impls that `l` are of overlap? As for impls of a trait, once all of these are known.
#[cold]
#[inline(never)]
pub fn twins(g: &'static G, fx: &mut fx::Fx, l: &[(Def, Def, u32)]) {
    // What each stands for, as an impl of a trait that has the type as its argument.
    let of = |x: Def| {
        let (args, np, b0, nb, tok) = if dk(x) == d::FN {
            let f = &g.fns[di(x)];
            (f.self_ty, f.np as u32, f.b0, f.nib as u32, f.sig)
        } else {
            let c = &g.consts[di(x)];
            (c.self_ty, c.np, c.b0, c.nb, c.tok)
        };
        TImpl { args, np, b0, nb, tok, rlx: u64::MAX, ..Default::default() }
    };
    let bad = l
        .iter()
        .filter_map(|&(x, y, n)| {
            let (a, b) = (of(x), of(y));
            (fx.conflict(&a, &b) || fx.near(&a, &b)).then(|| {
                let q = which(g, a.tok, b.tok);
                (g.order(q), n, q)
            })
        })
        .min_by_key(|x| x.0);
    if let Some((_, n, q)) = bad {
        fail(q, format!("duplicate definitions with name `{}`", g.name(n)));
    }
}
