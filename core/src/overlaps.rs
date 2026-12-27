//! Impls that are for the same type: errors, but for specialization, where one goes before the other.
use crate::lex::Token;
use crate::{decls::has_init, fx::Fx, glob::*, lex, lint, mac, structs::same_bounds};
use std::sync::atomic::Ordering::*;

impl G {
    /// Of the head of the impl whose type is at `tok`: 1 there are lifetimes in what it is for, 2 `'static` is
    /// anywhere, 4 a type parameter is bounded by one.
    pub fn head_lifes(&self, tok: u32) -> u8 {
        let life = |q: u32| self.tok(q).kind() == lex::k::LIFE;
        let mut p = tok;
        while p > 0 && self.tok(p) != lex::kw(lex::s::IMPL) {
            p -= 1;
        }
        let (mut r, mut param) = (0, false);
        while !matches!(self.tok(p).kind(), lex::k::LC | lex::k::SEMI | lex::k::EOF) {
            if self.tok(p) == lex::k::COLON {
                param = !life(p - 1);
            }
            if matches!(self.tok(p), lex::k::COMMA | lex::k::LT) {
                param = false;
            }
            if life(p) {
                r |= (p >= tok) as u8
                    | ((self.tok(p).payload() == lex::s::STATIC) as u8) << 1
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
        while !matches!(self.tok(p).kind(), k::LC | k::SEMI | k::EOF) && self.tok(p) != lex::kw(lex::s::WHERE) {
            let called = self.tok(p) == lex::kw(lex::s::FN)
                || self.tok(p).kind() == k::IDENT
                    && matches!(self.name(self.tok(p).payload()), "Fn" | "FnMut" | "FnOnce");
            if called && self.tok(p + 1).kind() == k::LP {
                return (p + 2..p + 1 + self.tok(p + 1).payload())
                    .any(|q| matches!(self.tok(q), k::AND | k::ANDAND) && self.tok(q + 1).kind() != k::LIFE);
            }
            p += 1;
        }
        false
    }
}

/// `Fx::denied`, by impls that ask for no lifetime: whether `impl<'a, T: 'a> !Tr for &'a T` is for all `&T` is not
/// known.
#[cold]
fn denied_for_all(g: &'static G, fx: &mut Fx, a: &TImpl, b: &TImpl) -> bool {
    fx.denied(a, b)
        && !g
            .own_timpls()
            .any(|i| g.timpls[i].neg && g.head_lifes(g.timpls[i].tok) & 4 != 0)
}
/// Pairs of impls, by their numbers in `G::timpls`: one that specializes, and the other.
type Pairs = Vec<(TImplId, TImplId)>;

/// Rejects impls of one trait that could apply to the same type. With specialization it finds instead which impl goes
/// before which.
pub fn overlaps(g: &'static G, fx: &mut Fx) {
    let special = g.feat(mac::SPECIAL);
    let first = g.base.timpls;
    let of_self = |x: &TImpl| g.trargs(x.tr, &x.args)[0];
    let head = |x: &TImpl| g.head(of_self(x));
    let mut pairs = vec![];
    let many = g
        .own_timpls()
        .filter(|i| head(&g.timpls[*i]) == ANY)
        .nth(g.crowds.limits.1 as usize)
        .is_some();
    for i in g.own_timpls() {
        fx.alone(|fx| {
            let a = g.timpls[i];
            if a.part {
                return;
            }
            if a.neg && !g.is_auto(a.tr) {
                negative(g, fx, i);
                return;
            }
            if a.neg {
                if let (0, Tk::Struct(d) | Tk::Enum(d) | Tk::App(d, ..)) = (mods(a.args), g.kind(a.args)) {
                    same_bounds(g, fx, &g.adts[d], &a);
                }
            }
            // The library says of `&T` that it is no `DerefMut`, also for a `T` from here.
            let me = of_self(&a);
            if !a.neg && a.tr < g.base.traits && (mods(me) != 0 || g.is_box(me)) {
                for j in g.impls_of(a.tr).into_iter().filter(|j| *j < first) {
                    let b = g.timpls[j];
                    if b.neg && !g.is_auto(a.tr) && fx.conflict(&a, &b) {
                        fail(
                            a.tok,
                            format!(
                                "found both positive and negative implementation of trait `{}` for type `{}`",
                                g.name(g.traits[a.tr].name),
                                g.tyname(me)
                            ),
                        );
                    }
                }
            }
            let mut one = |j: TImplId| {
                if !g.timpls[j].part {
                    compare(g, fx, special, &mut pairs, i, j);
                }
            };
            let mut l = g.rivals(i, many);
            while let Some((c, _)) = l.next(g) {
                one(c);
            }
            // An associated type may be any type.
            if g.is_proj(Ty::of_bits(head(&a))) && !a.neg {
                for j in g.impls_of(a.tr).into_iter() {
                    if j != i && !g.timpls[j].neg {
                        one(j);
                    }
                }
            }
            // Those for all types in this crate test this one; those of other crates do not.
            if first.row() != 0 && head(&a) != ANY {
                let mut next = g.first_impl(a.tr, ANY);
                while let Some(c) = next {
                    if c < first {
                        one(c);
                    }
                    next = g.next_impl(c);
                }
            }
        });
    }
    if special {
        // `default impl`s are in no list.
        for i in g.all(&g.timpls).filter(|i| g.timpls[*i].part) {
            for j in g.all(&g.timpls) {
                let b = g.timpls[j];
                if j != i && b.tr == g.timpls[i].tr && !b.neg && (!b.part || j < i) && i.max(j) >= first {
                    compare(g, fx, special, &mut pairs, i, j);
                }
            }
        }
        inherit(g, &pairs);
        if !g.feat(mac::SPECALL) {
            for i in g.own_timpls() {
                let (a, t) = (g.timpls[i], &g.traits[g.timpls[i].tr]);
                if !a.neg && !t.may_overlap() && (a.par.is_some() || t.is_always()) {
                    fx.applies_always(&a);
                }
            }
        }
    } else if g.mac.feats.load(Relaxed) & mac::RUSTC != 0 {
        for a in g.timpls.slice(first, g.own_timpls().len()) {
            if g.traits[a.tr].is_always() {
                fail(a.tok, "implementing `rustc_specialization_trait` traits is unstable");
            }
        }
    }
}

/// Is negative impl `i` for a type that another impl is for? It is in no list, so this looks at all.
fn negative(g: &'static G, fx: &mut Fx, i: TImplId) {
    let a = g.timpls[i];
    let conflict = |later: &TImpl, first: Option<&TImpl>| {
        let name = g.name(g.traits[a.tr].name);
        let text = format!("conflicting implementations of trait `{name}`");
        match first {
            Some(first) => conflicting(g, first, later.tok, text).raise(),
            None => fail(later.tok, text),
        }
    };
    // Core has `impl<T: ?Sized> !Clone for &mut T`.
    if a.tr <= CLONE && mods(a.args) != 0 && (a.tr == CLONE || g.deref(a.args).0 != MUTREF) && !g.in_core(g.root.peek())
    {
        conflict(&a, None);
    }
    for j in g.all(&g.timpls) {
        let b = g.timpls[j];
        if j == i || b.tr != a.tr {
            continue;
        }
        if b.neg {
            if j < i && a.args == b.args {
                conflict(&a, Some(&b));
            }
        } else if fx.conflict(&a, &b) && !fx.denied(&a, &b) {
            conflict(&g.timpls[i.max(j)], Some(&g.timpls[i.min(j)]));
        }
    }
}

/// The error `text` about the impl at `tok`, with the place of the impl `first` before it.
#[cold]
pub fn conflicting(g: &G, first: &TImpl, tok: u32, text: String) -> CompileError {
    let error = CompileError::new(tok, text);
    if !g.own(first.tok) {
        return error;
    }
    let start = crate::spans::impl_start(g, first.tok);
    error.beside(start, crate::marks::Extent::Definition, "first implementation here")
}

/// What is said of impls `a` and `b` for the same type, with `_` for what both leave open.
#[cold]
pub fn conflict_text(g: &G, a: &TImpl, b: &TImpl) -> String {
    let open = |ty: Ty| mods(ty) == 0 && matches!(g.itself(ty), Some(Tk::Param(_)));
    let types: Vec<Ty> = g
        .trargs(a.tr, &a.args)
        .iter()
        .zip(g.trargs(a.tr, &b.args))
        .map(|(x, y)| if open(*x) { *y } else { *x })
        .collect();
    let written = g.written_args(a.tr, types[0], &types[1..]);
    let args: Vec<String> = written
        .iter()
        .map(|ty| crate::wording::without_params(&g.tyname(*ty)))
        .collect();
    let args = crate::wording::listed(&args);
    let of = if open(types[0]) {
        String::new()
    } else {
        format!(" for type `{}`", crate::wording::without_params(&g.tyname(types[0])))
    };
    format!("conflicting implementations of trait `{}{args}`{of}", g.name(g.traits[a.tr].name))
}

/// Fails if impls `i` and `j` of one trait may be for the same type, unless one goes before the other: that is noted in
/// `pairs`, or for lifetimes alone in `TImpl::par`. `special`: the crate has specialization.
fn compare(g: &'static G, fx: &mut Fx, special: bool, pairs: &mut Pairs, i: TImplId, j: TImplId) {
    let (a, b) = (g.timpls[i], g.timpls[j]);
    let t = &g.traits[a.tr];
    let later = g.timpls[i.max(j)];
    let conflict = || conflict_text(g, &a, &b);
    if !fx.conflict(&a, &b) {
        if !t.may_overlap() && fx.near(&a, &b) && !denied_for_all(g, fx, &a, &b) {
            // rustc only warns: types that bind other lifetimes are different ones.
            g.lint.note(g, later.tok, lint::l::coherence_leak_check, conflict());
        }
        return;
    }
    if t.may_overlap() && !a.neg && !b.neg {
        // The same but for lifetimes: which one is meant cannot be told. Nor by us which ones differ.
        if a.args == b.args && a.nb == 0 && b.nb == 0 && g.head_lifes(a.tok) & g.head_lifes(b.tok) & 1 != 0 {
            let me = g.tyname(g.trargs(a.tr, &a.args)[0]);
            fail(a.tok.min(b.tok), format!("type annotations needed: cannot satisfy `{me}: {}`", g.name(t.name)));
        }
        return;
    }
    if special && a.neg == b.neg {
        let (a_first, b_first) = (fx.specializes(&a, &b), fx.specializes(&b, &a));
        if a_first != b_first {
            let (child, parent) = if a_first { (i, j) } else { (j, i) };
            let (c, p) = (&g.timpls[child], &g.timpls[parent]);
            g.no_circle(c, p);
            // All of core's are taken for const.
            if c.konst || !p.konst || parent < g.base.timpls {
                pairs.push((child, parent));
                return;
            }
        }
    }
    if fx.denied(&a, &b) {
        return;
    }
    // `&dyn Fn(A)` is for no `&dyn Fn(&u8)`, in which the lifetime is any. As types have none, that is one of the first
    // here; so the other goes before it.
    let (a_any, b_any) = (g.takes_any_life(a.tok), g.takes_any_life(b.tok));
    if a_any != b_any && !a.neg && !b.neg {
        let (child, parent) = if a_any { (i, j) } else { (j, i) };
        if fx.holds_all_of(&g.timpls[parent], &g.timpls[child]) {
            if g.timpls[child].par.is_none() {
                g.timpls.at(child).par = Some(parent).into();
            }
            // Who asks for it is looked at later.
            g.lint.note(g, later.tok, lint::l::coherence_leak_check, conflict());
            return;
        }
    }
    let earlier = &g.timpls[i.min(j)];
    conflicting(g, earlier, later.tok, conflict()).raise();
}

/// Notes which impl each specializes: `l` has all pairs. Of the impls that one specializes each specializes the next,
/// as they overlap there. Then checks what the impls of this crate lack or replace, now that it is known what they
/// inherit.
#[cold]
fn inherit(g: &'static G, l: &[(TImplId, TImplId)]) {
    let above = |c: TImplId| {
        let (mut n, mut up) = (l.iter().filter(|x| x.0 == c).count(), g.timpls[c].par.get());
        while let Some(p) = up {
            n += 1;
            up = g.timpls[p].par.get();
        }
        n
    };
    let near: Vec<_> = l.iter().map(|&(c, p)| (c, above(p), p)).collect();
    for &(c, n, p) in &near {
        if near.iter().all(|x| x.0 != c || x.1 <= n) {
            g.timpls.at(c).par = Some(p).into();
        }
    }
    for i in g.own_timpls() {
        let im = g.timpls[i];
        if im.neg || im.items as usize + 1 > g.iitems.len() {
            continue;
        }
        let t = g.traits[im.tr];
        if im.tr <= CLONE && !g.by_hand(im.tr, im.args) {
            continue;
        }
        for k in 0..t.nf + t.nc + t.nt {
            let above = im.par.get().map_or(ImplItem::NONE, |p| g.climb(p, k).1);
            let (name, given) = if k < t.nf {
                let f = &g.fns[t.f0.nth(k)];
                (f.name, f.has_body())
            } else if k < t.nf + t.nc {
                let c = &g.consts[t.c0.nth(k - t.nf)];
                (c.name, has_init(g, c.tok))
            } else {
                let n = g.atys[t.t0.nth(k - t.nf - t.nc)].name;
                (n, n == lex::s::IMPL)
            };
            // What the impl right above leaves out is final as well.
            if g.iitems[(im.items + k) as usize].is_none() && above.is_none() && k >= t.nf + t.nc && !im.part {
                g.iitems
                    .set((im.items + k) as usize, g.default_type(t.t0.nth(k - t.nf - t.nc), im.args, im.np));
            }
            if g.iitems[(im.items + k) as usize].is_none() {
                if !given && above.is_none() && !im.part && !g.skips(&im, k) {
                    fail(im.tok, format!("not all trait items implemented, missing: `{}`", g.name(name)));
                }
            } else if im.par.get().is_some_and(|p| !g.is_default(&g.timpls[p], k)) {
                let v = g.iitems[(im.items + k) as usize].def();
                fail(
                    if k < t.nf {
                        g.fns[FnId::of(v)].sig
                    } else if k < t.nf + t.nc {
                        g.consts[ConstId::of(v)].tok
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
pub fn cands(g: &'static G, fx: &mut Fx, clash: &[(Ty, u32, Def)]) -> Vec<(Def, Def, u32)> {
    let mut twins = vec![];
    let mut bad = vec![];
    for &(owner, n, x) in clash {
        let old = g.names.get(Owner::of_type(owner), n).val;
        // A variant hides all others of its name.
        if dk(old) == d::VARIANT {
            continue;
        }
        let mut c = if dk(old) == d::CANDS {
            di(old) as u32
        } else {
            let c = g.cands.push(Cand { def: old, next: 0 });
            g.names.set(Owner::of_type(owner), n, 1, mkdef(d::CANDS, c));
            c
        };
        let of = |x: Def| match dk(x) {
            d::FN => {
                let f = &g.fns[FnId::of(x)];
                ((f.self_ty, f.igt), f.sig)
            }
            d::CONST => {
                let c = &g.consts[ConstId::of(x)];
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
                    dk(*x) == d::FN && g.fns[FnId::of(*x)].nib != 0
                        || dk(*x) == d::CONST && g.consts[ConstId::of(*x)].nb != 0
                }) {
                    twins.push((def, x, n));
                    if next == 0 {
                        break;
                    }
                    c = next - 1;
                    continue;
                }
                let q = which(g, o.1, tok);
                bad.push((g.order(q), n, q, if q == o.1 - 1 { tok } else { o.1 } - 1));
            }
            if next == 0 {
                break;
            }
            c = next - 1;
        }
        g.cands.at(c as usize).next = g.cands.push(Cand { def: x, next: 0 }) + 1;
    }
    bad.sort_unstable();
    // Two expansions of a `macro m() {}` do not mean the same by a name.
    let is_other = |at: u32, other: u32| {
        let is_modern = |q: u32| g.ctx(q) != 0 && of_modern_macro(g, q);
        g.feat(mac::DECL) && g.ctx(at) != g.ctx(other) && (is_modern(at) || is_modern(other))
    };
    for (_, name, at, other) in bad.into_iter().filter(|x| !is_other(x.2, x.3)) {
        g.fault(duplicate(g, name, at, other));
    }
    twins
}

/// Was token `q` written by a `macro m() {}`, and not by a `macro_rules!`?
#[cold]
fn of_modern_macro(g: &G, q: u32) -> bool {
    let Ok(mut at) = guard(|| g.text_of(q)) else {
        return false;
    };
    while at > 1 && !matches!(g.tok(at).kind(), lex::k::EOF) {
        at -= 1;
        if matches!(g.tok(at).kind(), lex::k::RP | lex::k::RB | lex::k::RC) {
            at = crate::attr::open_of(g, at);
        } else if g.tok(at) == lex::kw(lex::s::MACRO) {
            return true;
        } else if g.tok(at).kind() == lex::k::MACID && g.tok(at).payload() == lex::s::MACRO_RULES {
            return false;
        }
    }
    false
}

/// Two items of a type are called `name`, at `at` and at `other`.
#[cold]
fn duplicate(g: &G, name: u32, at: u32, other: u32) -> CompileError {
    let name = g.name(name);
    CompileError::new(at, format!("duplicate definitions with name `{name}`"))
        .label(format!("duplicate definitions for `{name}`"))
        .beside(
            crate::attr::head_of(g, g.srcpos(other)),
            crate::marks::Extent::Definition,
            format!("other definition for `{name}`"),
        )
}

/// Of two items with one name whose names end at `a` and `b`: the later one if both are in one impl, else the earlier
/// one, as rustc does.
#[cold]
pub fn which(g: &G, a: u32, b: u32) -> u32 {
    let mut q = a.min(b);
    while q < a.max(b) && !matches!(g.tok(q).kind(), lex::k::RC | lex::k::EOF) {
        q += if mac::opens(g.tok(q)) { g.tok(q).payload() } else { 0 } + 1;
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
        .take_while(|q| g.tok(*q).kind() != lex::k::EOF)
        .filter(is)
        .nth(1)
        .unwrap_or(p)
}

/// Do the impls that `l` are of overlap? As for impls of a trait, once all of these are known.
#[cold]
#[inline(never)]
pub fn twins(g: &'static G, fx: &mut Fx, l: &[(Def, Def, u32)]) {
    // What each stands for, as an impl of a trait that has the type as its argument.
    let of = |x: Def| {
        let (args, np, b0, nb, tok) = if dk(x) == d::FN {
            let f = &g.fns[FnId::of(x)];
            (f.self_ty, f.np as u32, f.b0, f.nib as u32, f.sig)
        } else {
            let c = &g.consts[ConstId::of(x)];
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
                (g.order(q), n, q, if q == a.tok - 1 { b.tok } else { a.tok } - 1)
            })
        })
        .min_by_key(|x| x.0);
    if let Some((_, name, at, other)) = bad {
        duplicate(g, name, at, other).raise();
    }
}
