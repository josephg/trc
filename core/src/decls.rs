//! What is declared, once names are known: types in signatures, fields, bounds and impls, and whether all of that is
//! allowed. `signatures` does it in order; bodies come after that, in `instances.rs` and `fx.rs`.
use crate::{
    attr, attrform, cabi, ceval, collect,
    compile::macro_crate,
    derives::{copies, copy_fields, derived_bounds, derived_fields, derives},
    fx,
    glob::{self, *},
    impls::{coercions, for_proj, impl_types, inherent_impl, link_impl, plain_heads, trait_impl},
    inside, lex, life, mac,
    overlaps::{cands, overlaps, twins},
    par::{self, par},
    structs::{discs, drop_bounds, finite, laid, occur, occur_lifetimes, packed_tail, unions},
    subt,
};
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::Mutex;

/// Resolves some signatures and publishes their parameter lists. Returns the deferred ones.
pub fn sig_batch(g: &'static G, fx: &mut fx::Fx, fs: impl Iterator<Item = usize> + Clone, lazy: bool) -> Vec<usize> {
    let mut out = Vec::with_capacity(1024);
    let mut late = vec![];
    for f in fs.clone() {
        fx.reset_sig();
        fx.nolazy = lazy;
        fx.deferred = false;
        fx.signature(f, &mut out);
        // It is read again, from the bounds that it had, and finds out again whether it is `LEAK`.
        if fx.deferred {
            late.push(f);
            g.fns.at(f).vis &= !glob::LEAK;
            if fx.sigf.last().is_some_and(|x| x.0 == f as u32) {
                fx.sigf.pop();
            }
        }
    }
    fx.nolazy = false;
    let base = g.tylist.extend(&out);
    for f in fs {
        let f = g.fns.at(f);
        f.params += base;
    }
    if !fx.sigf.is_empty() {
        let base = g.bounds.extend(&fx.sigb);
        for &(f, b, n) in &fx.sigf {
            let f = g.fns.at(f as usize);
            (f.b0, f.nb) = (base + b, n as u16);
        }
        fx.sigb.clear();
        fx.sigf.clear();
    }
    late
}

/// Resolves function signatures in parallel. Aliases are resolved up front, one after the other; whatever needs a
/// constant evaluated is put aside and done serially, because evaluation memoises into shared tables.
fn fn_signatures(g: &'static G, fx: &mut fx::Fx, threads: usize) {
    let n = g.fns.len().min(*g.dfn0 as usize);
    let first = g.base.fns as usize;
    let threads = threads.min((n - first) / 512 + 1);
    fx.resolve_aliases();
    subt(" aliases");
    if threads == 1 {
        let l = sig_batch(g, fx, first..n, true);
        return late_signatures(g, fx, l);
    }
    let next = AtomicUsize::new(first);
    let late: Mutex<Vec<usize>> = Mutex::new(vec![]);
    let errs: Mutex<Vec<CompileError>> = Mutex::new(vec![]);
    par(threads, |_| {
        let mut fx = fx::Fx::new(g);
        let mut mine = vec![];
        loop {
            let s = next.fetch_add(256, Relaxed);
            if s >= n {
                break;
            }
            match guard(|| sig_batch(g, &mut fx, s..(s + 256).min(n), true)) {
                Ok(l) => mine.extend(l),
                Err(mut e) => {
                    g.blame(&mut e);
                    errs.lock().unwrap().push(e);
                }
            }
        }
        late.lock().unwrap().extend(mine);
    });
    subt(" par");
    if let Some(e) = errs
        .into_inner()
        .unwrap()
        .into_iter()
        .min_by_key(|e| (g.order(e.tok), e.msg.clone()))
    {
        std::panic::resume_unwind(Box::new(e));
    }
    let mut late = late.into_inner().unwrap();
    late.sort_unstable();
    let nlate = late.len();
    late_signatures(g, fx, late);
    subt(&format!(" late({nlate})"));
}

/// Those with constants. Each is finished before the next begins, as such a constant may read signatures too, also one
/// that has been read.
fn late_signatures(g: &'static G, fx: &mut fx::Fx, late: Vec<usize>) {
    for f in late {
        sig_batch(g, fx, f..f + 1, false);
    }
}

/// Resolves supertraits and other bounds of trait `i`, and those on its associated types.
pub fn trait_bounds(g: &G, i: usize) {
    let g: &'static G = unsafe { &*(g as *const G) };
    let t = *g.traits.at(i);
    if t.state != 0 {
        return;
    }
    g.traits.at(i).state = 1;
    let mut fx = ceval::evaluator(g);
    (fx.rlx, fx.szd, fx.sized) = (0, 0, false);
    fx.implied.clear();
    fx.enter_trait(i as u32, &t);
    let mut l = vec![];
    let (t0, me) = (t, fx.identity(i as u32));
    fx.super_bounds(t.tok, &mut l);
    if fx.rlx & 1 != 0 && fx.relaxes && !g.in_core(t.module) {
        fail(t.tok, "relaxed bounds are not permitted in the bounds of a trait or trait alias");
    }
    // Those on `Self` in a `where` are supertraits too.
    let (mut sup, rest): (Vec<Bound>, Vec<Bound>) = l.into_iter().partition(|b| g.bself(b) == t::PARAM0);
    let ns = sup.len() as u32;
    // So is what is said of an associated type of one of its own: `<Self::A as B>::C: D`.
    let inner = |b: &Bound| {
        let (mut t, mut n) = (g.bself(b), 0);
        while let Tk::Proj(a, x) = g.tys[(t & BASE) as usize] {
            if mods(t) != 0 || t & LOCAL != 0 {
                return false;
            }
            let (tr, x) = (g.atys[a as usize].tr, g.own_split(a, x).0);
            if (t0.t0..t0.t0 + t0.nt).contains(&a) {
                return n > 0 && x == me;
            }
            if tr & OPAQUE != 0 {
                return false;
            }
            n += 1;
            t = g.trargs(tr, &x)[0];
        }
        false
    };
    let (mut imp, mut rest): (Vec<Bound>, Vec<Bound>) =
        rest.into_iter().partition(|b| fx.implied.contains(b) || inner(b));
    // All that is said in an alias is implied by it.
    if t.spec == 3 {
        imp.append(&mut rest);
    }
    if imp.iter().any(|b| b.tr == i as u32) {
        fail(
            t.tok,
            format!(
                "cycle in the supertraits of `{}`: what is said of an associated type names the trait itself",
                g.name(t.name)
            ),
        );
    }
    sup.extend(imp);
    let na = sup.len() as u32;
    // And those on the associated types are as good as written there.
    let own = |b: &Bound| {
        let t = g.bself(b);
        if mods(t) != 0 || t & LOCAL != 0 {
            return None;
        }
        match g.tys[t as usize] {
            Tk::Proj(a, x) if (t0.t0..t0.t0 + t0.nt).contains(&a) && x == me => Some(a),
            _ => None,
        }
    };
    let (its, rest): (Vec<Bound>, Vec<Bound>) = rest.into_iter().partition(|b| own(b).is_some());
    let own: Vec<(u32, Bound)> = its.into_iter().map(|b| (own(&b).unwrap(), b)).collect();
    sup.extend(rest);
    fx.param_bounds(t.gt, &mut sup, true);
    let x = g.traits.at(i);
    (x.b0, x.ns, x.na, x.nb, x.state, x.sized) = (g.bounds.extend(&sup), ns, na, sup.len() as u32, 2, fx.sized);
    if let Some(m) = sup_cycle(g, i, i, i, &mut vec![]) {
        let t = g.traits[m];
        fail(t.tok, format!("cycle in the supertraits of `{}`", g.name(t.name)));
    }
    // An alias holds for whatever has all of it.
    if t.spec == 3 {
        let x = *x;
        let rlx = (fx.rlx & !fx.szd) & !1 | !x.sized as u64;
        let id = g.timpls.push(TImpl {
            tr: i as u32,
            args: me,
            np: t.np,
            b0: x.b0,
            nb: x.nb,
            items: 0,
            next: 0,
            tok: t.tok,
            neg: false,
            part: false,
            konst: t.konst,
            rlx,
            dfl: false,
            par: 0,
        });
        g.names.set(TROWN | i as u32, HEAD | g.head(t::PARAM0), 1, id + 1);
        return ceval::done(fx);
    }
    let (b0, nb) = (x.b0 + na, x.nb - na);
    for f in t.f0..t.f0 + t.nf {
        let f = g.fns.at(f as usize);
        (f.b0, f.nb) = (b0, nb as u16);
    }
    for c in t.c0..t.c0 + t.nc {
        let c = g.consts.at(c as usize);
        (c.b0, c.nb) = (b0, nb);
    }
    for a in t.t0..t.t0 + t.nt {
        let x = g.atys[a as usize];
        if x.name == lex::s::IMPL {
            continue;
        }
        if x.np != 0 || g.tok(x.tok) != lex::k::SEMI {
            fx.gat_decl(i as u32, a);
        }
        if own.iter().any(|x| x.0 == a) {
            let x = g.atys.at(a as usize);
            let mut l = g.bounds.slice(x.b0 as usize, x.nb as usize).to_vec();
            l.extend(own.iter().filter(|x| x.0 == a).map(|x| x.1));
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        }
    }
    ceval::done(fx);
}

/// Do the supertraits of trait `at`, as far as they are read, lead to `i`? The first trait of the cycle; `min` is that
/// of the way so far.
fn sup_cycle(g: &G, i: usize, at: usize, min: usize, seen: &mut Vec<u32>) -> Option<usize> {
    let t = g.traits[at];
    g.bounds
        .slice(t.b0 as usize, t.ns as usize)
        .iter()
        .filter(|b| b.tr & BIND == 0)
        .find_map(|b| {
            if b.tr as usize == i {
                return Some(min);
            }
            if seen.contains(&b.tr) {
                return None;
            }
            seen.push(b.tr);
            sup_cycle(g, i, b.tr as usize, min.min(b.tr as usize), seen)
        })
}

fn traits(g: &'static G) {
    if g.core.0 == *g.root {
        for i in 0..NBT as usize {
            trait_bounds(g, i);
        }
    }
    for i in g.base.traits as usize..g.traits.len() {
        trait_bounds(g, i);
    }
    fn all(g: &G, i: u32, at: u32, l: &mut Vec<(u32, u32)>) {
        let t = &g.traits[at as usize];
        for b in g.bounds.slice(t.b0 as usize, t.ns as usize) {
            if b.tr & BIND == 0 {
                if g.traits[b.tr as usize].spec == 3 {
                    all(g, i, b.tr, l);
                } else {
                    l.push((b.tr, i));
                }
            }
        }
    }
    for i in 0..g.traits.len() as u32 {
        if g.traits[i as usize].spec == 3 {
            all(g, i, i, g.stands.get_mut());
        }
    }
}

/// Is there a `=` before the `;` that ends the const whose `:` is at `q`?
pub fn has_init(g: &G, mut q: u32) -> bool {
    loop {
        match g.tok(q) & 63 {
            lex::k::EQ | lex::k::GE | lex::k::SHREQ => return true,
            lex::k::SEMI => return false,
            lex::k::LP | lex::k::LB => q += g.tok(q) >> 6,
            _ => {}
        }
        q += 1;
    }
}

/// Rejects items of traits that need `Self` to be `Sized` where it may not be; for bodies see `Fx::check_unsized`.
fn self_by_value(g: &G) {
    for i in g.base.traits as usize..g.traits.len() {
        let t = g.traits[i];
        if t.nt != 0 && !inside() {
            fx::gat::lent_by_self(g, i);
        }
        if g.self_sized(i as u32) || g.in_core(t.module) {
            continue;
        }
        let no = |tk| fail(tk, "the size for values of type `Self` cannot be known: `Self: Sized` is needed");
        for b in g.bounds.slice(t.b0 as usize, t.nb as usize) {
            if b.tr & BIND == 0
                && g.trargs(b.tr, &b.args)[1..].iter().enumerate().any(|(i, t)| {
                    g.holds_self(*t, true)
                        && !(*t == t::PARAM0 && {
                            let x = &g.traits[b.tr as usize];
                            let mut wh = x.tok;
                            while !matches!(g.tok(wh), lex::k::LC | lex::k::SEMI | lex::k::EOF)
                                && g.tok(wh) & 63 != lex::k::LC
                                && g.tok(wh) != lex::kw(lex::s::WHERE)
                            {
                                wh += 1;
                            }
                            fx::relaxed_in(g, x.gt, if g.tok(wh) == lex::kw(lex::s::WHERE) { wh } else { 0 }, i as u32)
                        })
                })
            {
                no(t.tok - 1);
            }
        }
        for f in g.fns.slice(t.f0 as usize, t.nf as usize) {
            if !f.sized
                && g.tylist
                    .slice(f.params as usize, f.nparams as usize)
                    .iter()
                    .chain([&f.ret])
                    .any(|t| g.holds_self(*t, f.body != 0))
            {
                no(f.sig);
            }
        }
    }
}

/// Checks the defaults of associated types: what their traits ask of the types must hold for them, whatever `Self` is.
#[cold]
fn default_types(g: &'static G, fx: &mut fx::Fx, tr: u32) {
    /// `t` with `new` in the place of `old`, as one of the types in a trait reference.
    fn put(g: &G, t: Ty, old: Ty, new: Ty) -> Ty {
        if t == old {
            return new;
        }
        match g.tys[(t & BASE) as usize] {
            Tk::Tuple(a, n) if mods(t) == 0 => g.intern_tuple(
                &g.tylist
                    .slice(a as usize, n as usize)
                    .iter()
                    .map(|t| put(g, *t, old, new))
                    .collect::<Vec<_>>(),
            ),
            _ => t,
        }
    }
    let t = g.traits[tr as usize];
    for it in t.t0..t.t0 + t.nt {
        let x = g.atys[it as usize];
        if x.hid == 0 || x.name == lex::s::IMPL || x.np != 0 {
            continue;
        }
        let (at, new) = (x.tok - 1, x.hid - 1);
        fx.enter_wf(0, 0, None, at);
        fx.assume_self(tr);
        fx.assume_all(g.bounds.slice(t.b0 as usize, t.nb as usize));
        let me = g.intern(Tk::Proj(it, fx.identity(tr)));
        if !x.rlx && (g.lacking(new) || fx.unsized_(new)) {
            fail(at, format!("the size of `{}` is not known, as an associated type must be", g.tyname(new)));
        }
        let real = fx.nz(new);
        fx.wf(real, at);
        for b in g.bounds.slice(x.b0 as usize, x.nb as usize) {
            let a = fx.nz(put(g, b.args, me, new));
            fx.demand(b.tr, a, at);
        }
    }
}

/// Checks that types outside of bodies meet the bounds of the structs and enums they apply (if `full`), that the traits
/// of which they name associated types are implemented, and that the bounds of items meet those of the traits in them.
fn well_formed(g: &'static G, fx: &mut fx::Fx, full: bool) {
    // Hardly any trait asks for something other than its supertraits.
    let ask = |t: &Trait| t.nb > t.ns;
    // What is asked of an associated type of a trait of its own may lead back to where it is asked.
    let knot = |b: &Bound| {
        let t = g.bself(b);
        mods(t) == 0 && matches!(g.tys[t as usize], Tk::Proj(i, _) if i >= g.base.atys)
    };
    let more = full
        || g.traits
            .slice(g.base.traits as usize, g.traits.len() - g.base.traits as usize)
            .iter()
            .any(ask)
        || g.bounds
            .slice(g.base.bounds as usize, g.bounds.len() - g.base.bounds as usize)
            .iter()
            .any(|b| b.tr & BIND == 0 && (ask(&g.traits[b.tr as usize]) || knot(b)));
    let j = |t: &Ty| *t != NONE && g.hasj(*t);
    let own = g.atys.slice(0, g.atys.len()).iter().any(|x| x.sized || x.nw != 0);
    for (it, a, tk) in std::mem::take(&mut *g.gats.lock().unwrap()) {
        fx.enter_wf(0, 0, None, tk);
        let a = fx.nz(a);
        fx.own_where(it, a, tk);
    }
    for i in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[i];
        let l = g.tylist.slice(f.params as usize, f.nparams as usize);
        // A body looks at the types itself, but not at what associated types ask for.
        let a = if full {
            l.iter()
                .chain([&f.ret, &f.self_ty])
                .any(|t| *t != NONE && *t & BASE >= t::NPRIM)
        } else {
            (f.body == 0 || own) && l.iter().chain([&f.ret]).any(j)
        };
        let b = more && f.nb != 0;
        if !(a || b) {
            continue;
        }
        fx.enter_wf(0, 0, Some(f), f.sig);
        fx.cur = i as u32;
        if a {
            for t in l.iter().chain([&f.ret]) {
                if *t != NONE {
                    fx.wf_own(*t, f.sig);
                    let t = fx.nz(*t);
                    fx.wf(t, f.sig);
                }
            }
        }
        let around = || {
            g.impls
                .slice(0, g.impls.len())
                .iter()
                .find(|m| g.items(m).iter().any(|x| x.1 == mkdef(d::FN, i as u32)))
                .map_or(f.sig, |m| m.ty_tok)
        };
        if a && f.self_ty != NONE {
            glob::moved(f.sig, around, || {
                let t = fx.nz(f.self_ty);
                fx.wf(t, f.sig);
            });
        }
        if b {
            fx.wf_bounds(f.b0, f.nb as u32, f.sig);
        }
    }
    for i in g.base.adts as usize..g.adts.len() {
        let a = &g.adts[i];
        let l = g.fields.slice(a.f0 as usize, a.nf as usize);
        if a.np == 0 && a.wh != 0 && l.iter().any(|f| j(&f.ty)) {
            continue;
        } // its bounds never hold
        if !(full || more && a.nb != 0 || l.iter().any(|f| j(&f.ty))) {
            continue;
        }
        fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
        attr::each_field(g, a, true, |f| {
            fx.wf_own(f.ty, a.tok - 1);
            let t = fx.nz(f.ty);
            fx.wf(t, a.tok - 1);
        });
        if more {
            fx.wf_bounds(a.b0, a.nb, a.tok - 1);
        }
    }
    if full {
        for i in g.base.consts as usize..g.consts.len() {
            let c = &g.consts[i];
            if c.kind == 1 && c.ty != NONE {
                fx.enter_wf(0, 0, None, c.tok + 1);
                fx.wf(c.ty, c.tok + 1);
            }
        }
    }
    if more {
        for i in g.base.traits as usize..g.traits.len() {
            let t = &g.traits[i];
            if t.nb == 0 && !(t.t0..t.t0 + t.nt).any(|a| g.atys[a as usize].nb != 0) {
                continue;
            }
            fx.enter_wf(0, 0, None, t.tok - 1);
            fx.assume_self(i as u32);
            fx.assume_all(g.bounds.slice(t.b0 as usize, t.nb as usize));
            fx.wf_bounds(t.b0, t.nb, t.tok - 1);
            for x in g.atys.slice(t.t0 as usize, t.nt as usize) {
                // One that stands for `impl Trait` in a fn names the parameters of that.
                if let Some(f) = Some(x.name).filter(|n| *n == lex::s::IMPL).and_then(|_| g.fn_around(t, x)) {
                    let f = &g.fns[f as usize];
                    fx.assume_all(g.bounds.slice(f.b0 as usize, f.nb as usize));
                }
                fx.assume_all(g.bounds.slice(x.w0 as usize, x.nw as usize));
                fx.wf_bounds(x.b0, x.nb, x.tok - 1);
            }
        }
    }
    for i in g.base.timpls as usize..g.timpls.len() {
        let m = g.timpls[i];
        if m.neg || !(full || more && m.nb != 0) {
            continue;
        }
        let t = g.traits[m.tr as usize];
        fx.enter_wf(m.b0, m.nb, None, m.tok);
        fx.wf_bounds(m.b0, m.nb, m.tok);
        if !full {
            continue;
        }
        for t in g.trargs(m.tr, &m.args) {
            let t = fx.nz(*t);
            fx.wf(t, m.tok);
        }
        for (k, v) in g
            .iitems
            .slice((m.items + t.nf + t.nc) as usize, t.nt as usize)
            .iter()
            .enumerate()
        {
            let it = t.t0 + k as u32;
            glob::moved(
                m.tok,
                || g.given_at(&m, it),
                || {
                    if g.atys[it as usize].np != 0 {
                        fx.enter_wf(m.b0, m.nb, None, m.tok);
                        fx.gat_impl(i as u32, &m, it);
                    }
                    if *v == 0 {
                        return;
                    } // inherited, or not needed
                    let x = &g.atys[it as usize];
                    let own = if x.name == lex::s::IMPL {
                        g.fn_around(&t, x).map_or(0, |f| g.iitems[(m.items + f - t.f0) as usize])
                    } else {
                        0
                    };
                    if own != 0 {
                        let f = &g.fns[di(own)];
                        fx.assume_all(g.bounds.slice(f.b0 as usize, f.nb as usize));
                    }
                    let t = fx.nz(*v - 1);
                    fx.wf(t, m.tok);
                    if own != 0 || x.np != 0 {
                        fx.enter_wf(m.b0, m.nb, None, m.tok);
                    }
                },
            );
        }
    }
}

/// `f(fx, i, out)` for all `i < n`, by several threads in batches of `N`, each with a list `out`; these in order. What
/// needs a constant evaluated or an alias resolved (`Fx::deferred`: `f` must then write nothing) is done afterwards by
/// one thread, because that memoises into shared tables; `before` gets the numbers of these first.
fn each<R: Send>(
    g: &'static G,
    fx: &mut fx::Fx,
    threads: usize,
    n: usize,
    f: impl Fn(&mut fx::Fx, usize, &mut Vec<R>) + Sync,
    before: impl FnOnce(&[usize]),
) -> Vec<R> {
    const N: usize = 128;
    let l = par::map(
        threads.min(n / (4 * N) + 1),
        n.div_ceil(N),
        |_| fx::Fx::new(g),
        |fx, b| {
            let (mut out, mut late) = (vec![], vec![]);
            let (mut i, end) = (b * N, n.min((b + 1) * N));
            while i < end {
                let r = guard(|| {
                    while i < end {
                        (fx.nolazy, fx.deferred) = (true, false);
                        f(fx, i, &mut out);
                        if fx.deferred {
                            late.push(i);
                        }
                        i += 1;
                    }
                });
                // What went wrong after a wrong guess does not count.
                if let Err(e) = r {
                    let d = fx.deferred;
                    *fx = fx::Fx::new(g);
                    if !d {
                        return Err(e);
                    }
                    late.push(i);
                    i += 1;
                }
            }
            Ok((out, late))
        },
    );
    let (mut out, mut late) = (vec![], vec![]);
    for r in l {
        match r {
            Ok((o, l)) => {
                out.extend(o);
                late.extend(l);
            }
            Err(e) => std::panic::resume_unwind(Box::new(e)),
        }
    }
    fx.nolazy = false;
    before(&late);
    for i in late {
        fx.deferred = false;
        f(fx, i, &mut out);
    }
    out
}

/// Some type is too big: no fn that is made, as far as names tell, may have it as parameter or result.
#[cold]
fn big_signatures(g: &G, lib: bool) {
    use lex::{k, kw, s};
    let exports: Vec<u32> = g.exports.lock().unwrap().iter().map(|e| e.0).collect();
    let public = |sig: u32| (sig.saturating_sub(7)..sig).any(|q| g.tok(q) == kw(s::PUB) && g.tok(q + 1) & 63 != k::LP);
    let last = g.crates.last().map_or(0, |c| c.tok);
    for i in g.base.fns as usize..g.fns.len() {
        let f = &g.fns[i];
        if f.body == 0 || f.np != 0 || f.tr != 0 || f.self_ty != NONE || f.derived() || f.sig < last {
            continue;
        }
        let named = || {
            g.files
                .cuts
                .iter()
                .filter(|c| c.base >= last)
                .any(|c| (c.base..c.base + c.n).any(|q| q != f.sig - 1 && g.tok(q) == g.tok(f.sig - 1)))
        };
        if !(exports.contains(&(i as u32)) || if lib { public(f.sig) } else { named() }) {
            continue;
        }
        for t in g.tylist.slice(f.params as usize, f.nparams as usize).iter().chain([&f.ret]) {
            if mods(*t) == 0 && !g.hasj(*t) && !g.no_size(*t) {
                glob::moved(0, || f.sig - 1, || g.layout(*t));
            }
        }
    }
}

/// Resolves impl headers, field types, discriminants, signatures and constants.
/// `lib`: there is no `main`.
/// `f()`; an error without a place is at `tok`.
fn placed<R>(tok: u32, f: impl FnOnce() -> R) -> R {
    guard(f).unwrap_or_else(|mut e| {
        if e.tok == 0 {
            e.tok = tok;
        }
        std::panic::resume_unwind(Box::new(e))
    })
}

pub fn signatures(g: &'static G, threads: usize, lib: bool) {
    let mut fx = fx::Fx::new(g);
    let tr = g.traits.len() as u32 > NBT;
    if tr {
        traits(g);
    }
    let impls = g.impls.slice(0, g.impls.len());
    let late = std::cell::RefCell::new(vec![]);
    let clash = each(
        g,
        &mut fx,
        threads,
        impls.len(),
        |fx, i, clash| {
            fx.lf = 0;
            if impls[i].for_tok != 0 {
                trait_impl(g, fx, &impls[i])
            } else {
                inherent_impl(g, fx, &impls[i], clash)
            }
            if fx.lf != 0 || impls[i].lt != 0 {
                g.note_life(0, i);
            }
        },
        |l| {
            // What those run, for constants in their headers, may need the others.
            let mut l = l.iter().peekable();
            for (i, im) in impls.iter().enumerate() {
                if l.next_if_eq(&&i).is_some() {
                    late.borrow_mut().push(i);
                } else if im.for_tok != 0 && !for_proj(g, im) {
                    link_impl(g, im);
                }
            }
        },
    );
    let twin = cands(g, &mut fx, &clash);
    for i in late.into_inner() {
        let im = &impls[i];
        if im.for_tok != 0 && !for_proj(g, im) {
            link_impl(g, im);
        }
    }
    let der0 = g.timpls.len();
    if g.core.0 != 0 {
        subt(" headers");
        derives(g);
        subt(" derives");
    } else if let Some(a) = (g.base.adts as usize..g.adts.len())
        .map(|i| &g.adts[i])
        .find(|a| a.der & 127 != 0)
    {
        fail(a.tok, "unsupported derive without our core");
    }
    // What core has to drop only matters to those who use it. What macros that are programs will write is not known.
    // The future of an `async fn` counts as one that has something to drop, which tells if it is kept until its scope
    // ends.
    if *g.mac.procs || g.syms.drops.lock().unwrap().iter().any(|s| g.leads(*s)) || g.syms.occurs("await") {
        *g.mayd.get_mut() = true;
    }
    if *g.dr && !g.base.dr {
        g.list_item(
            lex::s::FDROP,
            g.titems
                .push(TItem { def: mkdef(d::FN, g.traits[DROP as usize].f0), tr: DROP, next: 0, n: 0 }),
        );
    }
    let tr = tr || *g.mayd || *g.hc;
    *g.ready.get_mut() = 1;
    if tr {
        for (i, im) in impls.iter().enumerate() {
            if im.for_tok != 0 {
                fx.lf = 0;
                impl_types(g, &mut fx, im, im.id as usize);
                if fx.lf != 0 {
                    g.note_life(0, i);
                }
            }
        }
    }
    *g.ready.get_mut() = 2;
    if tr {
        plain_heads(g, &mut fx, impls);
    }
    // `impl Bar<<Foo as T>::A>`.
    let l = std::mem::take(&mut *g.selfj.lock().unwrap());
    for x in l {
        fx.reset();
        match dk(x) {
            d::FN => {
                let f = g.fns.at(di(x));
                (fx.p, fx.module) = (f.sig, f.module);
                f.self_ty = fx.nz(f.self_ty);
            }
            _ => {
                let c = g.consts.at(di(x));
                (fx.p, fx.module) = (c.tok, c.module);
                c.self_ty = fx.nz(c.self_ty);
            }
        }
    }
    for i in g.base.adts as usize..g.adts.len() {
        let a = *g.adts.at(i);
        if a.np == 0 && a.wh == 0 {
            continue;
        }
        let mut l = vec![];
        fx.lf = 0;
        fx.enter_adt(&a);
        if a.wh != 0 {
            (fx.p, fx.own_adt) = (a.wh, i as u32);
            fx.where_bounds(&mut l);
            fx.own_adt = NONE;
        }
        fx.param_bounds(a.gt, &mut l, true);
        if fx.lf != 0 {
            g.note_life(1, i);
        }
        if a.np != 0 && !l.is_empty() {
            let x = g.adts.at(i);
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
            *g.adtb.get_mut() = true;
            g.wfs.store(true, Relaxed);
        }
        // One that names a lifetime counts within the type, also if it never holds; any other is looked at by itself.
        else if !l.is_empty() {
            let x = g.adts.at(i);
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        }
    }
    // What a constant means may depend on it.
    let spec = tr && g.feat(mac::SPECIAL);
    if spec {
        overlaps(g, &mut fx);
    }
    subt("impls");
    // A constant that one of these needs may need others.
    for i in g.base.adts as usize..g.adts.len() {
        placed(g.adts[i].tok, || ceval::fields(g, i as u32));
    }
    occur_lifetimes(g);
    occur(g);
    finite(g);
    subt("fields");
    if der0 != g.timpls.len() {
        derived_bounds(g, der0);
    }
    for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
        if a.nvariants != 0 {
            discs(g, a);
        }
    }
    subt("discs");
    // Those of a library go to its file, so their order matters.
    let (b, n) = (g.base.adts as usize, g.adts.len() - g.base.adts as usize);
    let waits = |a: &Adt| {
        let r = g.aliased.load(Relaxed)
            && g.has_opaque(
                if a.np == 0 {
                    a.ty
                } else {
                    g.intern_app(
                        match g.tys[a.ty as usize] {
                            Tk::Struct(d) | Tk::Enum(d) => d,
                            _ => return false,
                        },
                        &(0..a.np).map(|i| t::PARAM0 + i as u32).collect::<Vec<_>>(),
                    )
                },
                0,
            );
        if r {
            g.later.lock().unwrap().push(a.ty);
        }
        r
    };
    // Its bounds never hold.
    let vain = |a: &Adt| g.fields.slice(a.f0 as usize, a.nf as usize).iter().any(|f| g.hasj(f.ty));
    let l = par::map(
        if lib { 1 } else { threads.min(n / 64 + 1) },
        n.div_ceil(32),
        |_| (),
        |_, k| {
            guard(|| {
                for i in b + k * 32..b + n.min((k + 1) * 32) {
                    let a = &g.adts[i];
                    placed(a.tok, || {
                        if waits(a) || a.wh != 0 && a.np == 0 && vain(a) {
                        } else if a.np == 0 {
                            laid(g, a.ty);
                        } else if a.kind == 3 {
                            g.discs(i as u32);
                        }
                    })
                }
            })
        },
    );
    for r in l {
        if let Err(e) = r {
            std::panic::resume_unwind(Box::new(e));
        }
    }
    if g.aliased.load(Relaxed) {
        g.unlaid(&g.later.lock().unwrap());
    }
    subt("layouts");
    *g.ready.get_mut() = 3;
    for i in b..g.adts.len() {
        let a = &g.adts[i];
        if a.repr & attr::TRANSPARENT != 0 || a.repr & attr::SIMD != 0 && a.kind != 3 {
            attr::thin(g, &g.adts[i]);
        }
        if a.repr & (attr::C | attr::PACKED) == attr::C | attr::PACKED {
            attr::aligned_within(g, a);
        }
    }
    let mut fx = fx::Fx::new(g);
    collect::within_check(g);
    fn_signatures(g, &mut fx, threads);
    if g.bigs.load(Relaxed) {
        big_signatures(g, lib);
    }
    *g.sigs.get_mut() = true;
    if tr {
        for i in g.base.timpls as usize..der0 {
            fx.opaque_rets(&g.timpls[i]);
        }
    }
    if g.aliased.load(Relaxed) || !g.definers.lock().unwrap().is_empty() {
        fx::opaque::link(g, &mut fx);
    }
    g.check_dyns();
    g.check_odds();
    subt("fnsigs");
    cabi::check(g);
    if tr {
        self_by_value(g);
        if !spec {
            overlaps(g, &mut fx);
        }
    }
    if !twin.is_empty() {
        twins(g, &mut fx, &twin);
    }
    subt("overlaps");
    // What a trait says of its own is wrong there, not where an impl takes it.
    if tr {
        for i in g.base.atys as usize..g.atys.len() {
            let x = &g.atys[i];
            if x.hid != 0 && x.tr & OPAQUE == 0 && x.name != lex::s::IMPL {
                default_types(g, &mut fx, x.tr);
            }
        }
    }
    for i in g.base.timpls as usize..der0 {
        fx.check_impl(i as u32, &g.timpls[i]);
    }
    if g.feat(mac::CONSTT) {
        fx::cond::places(g);
    }
    if g.feat(mac::STAGED) && !inside() {
        attrform::staged(g);
    }
    subt("check impls");
    if der0 != g.timpls.len() {
        derived_fields(g, &mut fx, der0);
    }
    subt("derived fields");
    if g.packed.load(Relaxed) {
        for a in g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize) {
            if a.repr & attr::PACKED != 0 && a.tail != t::UNIT {
                packed_tail(g, a);
            }
        }
    }
    // For core alone it is hardly ever needed; an alias of another crate may hide one.
    if !inside() {
        fx.open_decls();
    }
    if tr {
        well_formed(g, &mut fx, *g.adtb && (g.wfs.load(Relaxed) || !g.only_std()));
    }
    if *g.mayd {
        drop_bounds(g, &mut fx);
    }
    if tr && !inside() {
        for i in g.base.timpls as usize..g.timpls.len() {
            let im = &g.timpls[i];
            if im.nb != 0 {
                g.no_cycle(im);
            }
        }
    }
    if g.lang[La::COERCE as usize] != 0 {
        coercions(g, &mut fx);
    }
    copy_fields(g, &mut fx);
    if g.unions.load(Relaxed) {
        unions(g, &mut fx);
    }
    if *g.hc || g.packed.load(Relaxed) {
        copies(g, &mut fx);
    }
    let mut flats = std::mem::take(&mut *g.flats.lock().unwrap());
    flats.sort_by_key(|x| x.0);
    for (q, b) in flats {
        fx.reset();
        let a = fx.nz(b.args);
        if !g.holds(b.tr, a, 0) {
            fail(
                q,
                if b.tr & BIND != 0 {
                    "type mismatch resolving an associated type in a bound".into()
                } else {
                    g.unmet(b.tr, a)
                },
            );
        }
    }
    if !inside() && *g.main != NONE && g.mac.limit.load(Relaxed) == 0 {
        fail(0, "queries overflow the depth limit!");
    }
    if *g.procmac {
        macro_crate(g, &mut fx);
    }
    let mut nostd = false;
    if *g.procmac && !*g.testing {
        let f = g.fns.at(*g.start as usize);
        let l = [t::ISIZE, g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR)];
        (f.body, f.params, f.nparams, f.ret) = (f.sig, g.tylist.extend(&l), 2, t::ISIZE);
    } else if *g.testing {
        for t in &g.test_fns() {
            let mf = g.fns[t.f as usize];
            if mf.self_ty != NONE || mf.tr != 0 {
                fail(t.at, "the `#[test]` attribute may only be used on a free function");
            }
            if mf.asyn {
                fail(t.at, "async functions cannot be used for tests");
            }
            if t.flags & 4 != 0 {
                if mf.nparams != 1 {
                    fail(
                        attr::head_of(g, mf.sig - 1),
                        "functions used as benches must have signature `fn(&mut Bencher) -> impl Termination`",
                    );
                }
                let x = g.tylist[mf.params as usize];
                if mods(x) == 0
                    || g.deref(x).0 != MUTREF
                    || g.adt(g.deref(x).1).is_none_or(|a| g.name(a.name) != "Bencher")
                {
                    fail(mf.sig, format!("mismatched types: expected `&mut Bencher`, found `{}`", g.tyname(x)));
                }
            } else if mf.nparams != 0 {
                fail(attr::head_of(g, mf.sig - 1), "functions used as tests can not have any arguments");
            }
            if mf.np != 0 {
                fail(
                    attr::head_of(g, mf.sig - 1),
                    "functions used as tests can not have any non-lifetime generic parameters",
                );
            }
            if t.flags & 6 == 2 && g.tok(mf.sig + (g.tok(mf.sig) >> 6) + 1) == lex::k::ARROW {
                fail(attr::head_of(g, mf.sig - 1), "functions using `#[should_panic]` must return `()`");
            }
            if mf.opaques == 0
                && mf.ret != t::UNIT
                && mf.ret != t::NEVER
                && !g.holds(g.real_std("process", "Termination", 0).map_or(NONE, |t| di(t) as u32), mf.ret, 0)
            {
                fail(mf.sig, format!("the trait bound `{}: Termination` is not satisfied", g.tyname(mf.ret)));
            }
        }
        let f = g.fns.at(*g.start as usize);
        // Only native programs get the arguments that way.
        let l = if g.pw == 8 {
            vec![t::ISIZE, g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR)]
        } else {
            vec![]
        };
        (f.body, f.params, f.nparams, f.ret) = (f.sig, g.tylist.extend(&l), l.len() as u32, t::ISIZE);
    } else if !lib && *g.start == 0 && g.firsts.lock().unwrap().iter().any(|x| x.1 >= attr::FIRST) {
        fail(0, "unsupported: code that runs before `main`, in a program without that of Rust");
    } else if !lib && *g.main != u32::MAX && !g.feat(mac::NOMAIN) {
        let mf = g.fns[*g.main as usize];
        if mf.asyn {
            fail(mf.sig, "`main` function is not allowed to be `async`");
        }
        if mf.feat {
            fail(mf.sig, "`main` function is not allowed to have `#[target_feature]`");
        }
        if mf.track {
            fail(
                attr::attr_of(g, mf.sig - 1, "track_caller"),
                "`main` function is not allowed to be `#[track_caller]`",
            );
        }
        if mf.gt != 0 || matches!(g.tok(mf.sig - 1), lex::k::GT | lex::k::SHR) {
            fail(mf.sig - 1, "`main` function is not allowed to have generic parameters");
        }
        if g.find_where(mf.sig) != 0 {
            fail(mf.sig, "`main` function is not allowed to have a `where` clause");
        }
        if mf.nparams != 0 {
            fail(mf.sig, "`main` function must take no arguments");
        }
        if mf.cabi || mf.unsaf {
            fail(mf.sig, "`main` function has wrong type");
        }
        let real = g.real_std("rt", "lang_start", 1);
        if (real.is_none() || !matches!(g.unseen.std, 0 | NONE)) && g.lang[La::VALIST as usize] != 0 {
            nostd = true;
        }
        if real.is_some() {
            let tr = g.real_std("process", "Termination", 0).map_or(NONE, |t| di(t) as u32);
            // An opaque type is looked at in the call.
            if tr == NONE || mf.opaques == 0 && mf.ret != t::UNIT && !g.holds(tr, mf.ret, 0) {
                fail(mf.sig, format!("`main` has invalid return type `{}`", g.tyname(mf.ret)));
            }
            let f = g.fns.at(*g.start as usize);
            let l = if g.target.os != "wasi" {
                vec![t::ISIZE, g.ptr_to(g.ptr_to(t::U8, CPTR), CPTR)]
            } else {
                vec![]
            };
            (f.body, f.params, f.nparams, f.ret) = (mf.sig, g.tylist.extend(&l), l.len() as u32, t::ISIZE);
            *g.main.get_mut() = *g.start;
        }
    }
    *g.nstr0.get_mut() = g.objs.len() as u32;
    ceval::all(g);
    for c in g.consts.slice(g.base.consts as usize, g.consts.len() - g.base.consts as usize) {
        if c.kind != 0 && c.ty >= t::NEVER && mods(c.ty) == 0 && g.lx(c.ty).un {
            fail(c.tok - 1, "static of uninhabited type");
        }
    }
    let sync = g.lang[La::SYNC as usize];
    if !g.marks.lock().unwrap().is_empty() {
        attrform::later(g, lib);
    }
    if nostd {
        g.lasts.lock().unwrap().push(CompileError {
            tok: 0,
            msg: "using `fn main` requires the standard library".into(),
            at: None,
        });
    }
    for &(c, n) in g.exports.lock().unwrap().iter() {
        if n == attr::ALLOCATOR && c & !attr::OWN >= g.base.consts {
            let c = &g.consts[(c & !attr::OWN) as usize];
            let tr = g.galloc_fn(0).map_or(0, |x| x.0);
            if !g.holds(tr, c.ty, 0) {
                fail(c.tok + 1, format!("the trait bound `{}` is not satisfied", g.brname(tr, c.ty)));
            }
        }
    }
    if g.core.0 != 0 {
        for c in &g.consts.slice(g.base.consts as usize, g.consts.len() - g.base.consts as usize)[..] {
            if c.kind == 1 && !c.tls && has_init(g, c.tok) && !g.holds(sync, c.ty, 0) {
                fail(c.tok + 1, format!("`{}` cannot be shared between threads safely", g.tyname(c.ty)));
            }
        }
    }
    if tr {
        for c in g.base.consts as usize..g.consts.len() {
            fx.check_const(c);
        }
    }
    subt("consts");
    life::check(g);
    subt("lifetimes");
    *g.nstr1.get_mut() = g.objs.len() as u32;
}
