//! What is declared, once names are known: types in signatures, fields, bounds and impls, and whether all of that is
//! allowed. `signatures` does it in order; bodies come after that, in `instances.rs` and `fx.rs`.
use crate::{
    attr, attrform, cabi, ceval, collect,
    derives::{copies, copy_fields, derived_bounds, derived_fields, derives},
    entry, fx,
    fx::Fx,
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
pub fn sig_batch(g: &'static G, fx: &mut Fx, fs: impl Iterator<Item = usize> + Clone, lazy: bool) -> Vec<usize> {
    let mut out = Vec::with_capacity(1024);
    let mut late = vec![];
    for f in fs.clone() {
        let before = (out.len(), fx.sigb.len(), fx.sigf.len());
        let read = fx.reading(|fx| {
            out.truncate(before.0);
            fx.reset_sig();
            fx.nolazy = lazy;
            fx.deferred = false;
            fx.signature(f, &mut out);
        });
        if read.is_none() {
            out.truncate(before.0);
            if !fx.deferred {
                g.lose_fn(f);
            }
        }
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
fn fn_signatures(g: &'static G, fx: &mut Fx, threads: usize) {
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
        let mut fx = Fx::new(g);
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
fn late_signatures(g: &'static G, fx: &mut Fx, late: Vec<usize>) {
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
    if t.is_alias() {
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
    if t.is_alias() {
        let x = *x;
        let rlx = (fx.rlx & !fx.szd) & !1 | !x.sized as u64;
        let id = g.timpls.push(TImpl {
            tr: i as u32,
            args: me,
            np: t.np,
            b0: x.b0,
            nb: x.nb,
            items: 0,
            head: HEAD | g.head(t::PARAM0),
            tok: t.tok,
            neg: false,
            part: false,
            konst: t.konst,
            rlx,
            dfl: false,
            par: 0,
        });
        g.list_impl(i as u32, HEAD | g.head(t::PARAM0), id);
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
        if g.reading(|| trait_bounds(g, i)).is_none() {
            g.lose_trait(i);
        }
    }
    // Objects of these ask for something, see `Fx::wf_object`.
    let own = g.traits.slice(g.base.traits as usize, g.traits.len() - g.base.traits as usize);
    let names_item = |t: &Trait| {
        let sup = g.bounds.slice(t.b0 as usize, t.ns as usize);
        t.np > 1 && sup.iter().any(|b| b.tr & BIND != 0 && g.hasj(b.args))
    };
    if own.iter().any(names_item) {
        *g.adtb.get_mut() = true;
        g.wfs.store(true, Relaxed);
    }
    fn all(g: &G, i: u32, at: u32, l: &mut Vec<(u32, u32)>) {
        let t = &g.traits[at as usize];
        for b in g.bounds.slice(t.b0 as usize, t.ns as usize) {
            if b.tr & BIND == 0 {
                if g.traits[b.tr as usize].is_alias() {
                    all(g, i, b.tr, l);
                } else {
                    l.push((b.tr, i));
                }
            }
        }
    }
    let below = g
        .sees
        .list
        .iter()
        .filter_map(|c| crate::project::left(*c))
        .flat_map(|l| &l.aliases);
    let library = if g.win.no == 0 {
        g.base.traits as usize
    } else {
        crate::shared::ground_len(9)
    };
    let own = g.base.traits as usize..g.traits.len();
    for i in (0..library).chain(own).map(|i| i as u32).chain(below.copied()) {
        if g.traits[i as usize].is_alias() {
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
        g.alone(|| {
            let t = g.traits[i];
            if t.nt != 0 && !inside() {
                fx::gat::lent_by_self(g, i);
            }
            if g.self_sized(i as u32) || g.in_core(t.module) {
                return;
            }
            let no = |tk| fail(tk, "the size for values of type `Self` cannot be known at compilation time");
            for f in g.fns.slice(t.f0 as usize, t.nf as usize).iter().filter(|f| !f.sized) {
                let params = g.tylist.slice(f.params as usize, f.nparams as usize);
                let as_values = f.body != 0 && !g.feat(mac::UNSZ);
                for (i, ty) in params.iter().chain([&f.ret]).enumerate() {
                    if g.holds_self(*ty, as_values) {
                        g.alone(|| {
                            let start = crate::spans::sig_type(g, f.sig, i as u32);
                            // The part of the type that asks for it.
                            let part = guard(|| {
                                let adt = fx::sizes::needs_self(g, *ty)?;
                                (start..g.skip_ty(start)).find(|q| fx::sizes::is_application(g, *q, adt, "Self"))
                            });
                            no(part.ok().flatten().unwrap_or(start))
                        });
                    }
                }
            }
        });
    }
}

/// Checks the defaults of associated types: what their traits ask of the types must hold for them, whatever `Self` is.
#[cold]
fn default_types(g: &'static G, fx: &mut Fx, tr: u32) {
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
        if x.hid == 0 || x.name == lex::s::IMPL {
            continue;
        }
        let new = x.hid - 1;
        // Behind the `=`.
        let at = g.skip_eq(x.tok).map_or(x.tok - 1, |q| q + 1);
        fx.enter_wf(0, 0, None, at);
        fx.assume_self(tr);
        fx.assume_all(g.bounds.slice(t.b0 as usize, t.nb as usize));
        let args = if x.np == 0 {
            fx.identity(tr)
        } else {
            fx.assume_all(g.bounds.slice(x.w0 as usize, x.nw as usize));
            let own: Vec<Ty> = (0..x.np as u32).map(|i| t::PARAM0 + t.np as u32 + i).collect();
            g.intern_tuple(&[fx.identity(tr), g.intern_tuple(&own)])
        };
        let me = g.intern(Tk::Proj(it, args));
        let nobody_knows = new == t::PARAM0 && !g.self_sized(tr);
        if !x.rlx && (nobody_knows || g.lacking(new) || fx.unsized_(new)) {
            fail(at, format!("the size for values of type `{}` cannot be known at compilation time", g.tyname(new)));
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
fn well_formed(g: &'static G, fx: &mut Fx, full: bool) {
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
            .any(|b| b.tr & BIND == 0 && (ask(&g.traits[b.tr as usize]) || knot(b) || g.hasj(b.args)));
    let j = |t: &Ty| *t != NONE && g.hasj(*t);
    let own = g.all(&g.atys).map(|i| &g.atys[i]).any(|x| x.sized || x.nw != 0);
    for (it, a, tk) in std::mem::take(&mut *g.gats.lock().unwrap()) {
        fx.alone(|fx| {
            fx.enter_wf(0, 0, None, tk);
            let a = fx.nz(a);
            fx.own_where(it, a, tk);
        });
    }
    for (b0, nb, ty, tk) in std::mem::take(&mut *g.no_fns.lock().unwrap()) {
        fx.alone(|fx| {
            if more {
                fx.enter_wf(b0, nb, None, tk);
                fx.wf_bounds(b0, nb, tk);
                let ty = fx.nz(ty);
                fx.wf(ty, tk);
            }
        });
    }
    for i in g.base.fns as usize..g.fns.len() {
        fx.alone(|fx| {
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
                return;
            }
            fx.enter_wf(0, 0, Some(f), f.sig);
            fx.cur = i as u32;
            if a {
                for (i, t) in l.iter().chain([&f.ret]).enumerate() {
                    if *t != NONE {
                        let place = || crate::spans::sig_type(g, f.sig, i as u32);
                        fx.piece_at(f.sig, place, |fx| {
                            fx.wf_own(*t, f.sig);
                            let t = fx.nz(*t);
                            fx.wf(t, f.sig);
                        });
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
        });
    }
    for i in g.base.adts as usize..g.adts.len() {
        fx.alone(|fx| {
            let a = &g.adts[i];
            let l = g.fields.slice(a.f0 as usize, a.nf as usize);
            if a.np == 0 && a.wh != 0 && l.iter().any(|f| j(&f.ty)) {
                return;
            } // its bounds never hold
            if !(full || more && a.nb != 0 || l.iter().any(|f| j(&f.ty))) {
                return;
            }
            fx.enter_wf_adt(i as u32);
            attr::each_field(g, a, true, |f| {
                fx.piece(|fx| {
                    fx.wf_own(f.ty, a.tok - 1);
                    let t = fx.nz(f.ty);
                    fx.wf(t, a.tok - 1);
                });
            });
            if more {
                fx.wf_bounds(a.b0, a.nb, a.tok - 1);
            }
        });
    }
    if full {
        for i in g.base.consts as usize..g.consts.len() {
            fx.alone(|fx| {
                let c = &g.consts[i];
                if c.kind == 1 && c.ty != NONE {
                    fx.enter_wf(0, 0, None, c.tok + 1);
                    fx.wf(c.ty, c.tok + 1);
                }
            });
        }
    }
    if more {
        for i in g.base.traits as usize..g.traits.len() {
            fx.alone(|fx| {
                let t = &g.traits[i];
                if t.nb == 0 && !(t.t0..t.t0 + t.nt).any(|a| g.atys[a as usize].nb != 0) {
                    return;
                }
                fx.enter_wf(0, 0, None, t.tok - 1);
                // What is wrong with the bounds may show here already, where nobody knows a place.
                glob::moved(
                    0,
                    || t.tok - 1,
                    || {
                        fx.assume_self(i as u32);
                        fx.assume_all(g.bounds.slice(t.b0 as usize, t.nb as usize));
                    },
                );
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
            });
        }
    }
    for i in g.base.timpls as usize..g.timpls.len() {
        fx.alone(|fx| {
            let m = g.timpls[i];
            if m.neg || !(full || more && m.nb != 0) || g.incoherent(m.tr) {
                return;
            }
            let t = g.traits[m.tr as usize];
            fx.enter_wf_impl(&m);
            fx.wf_bounds(m.b0, m.nb, m.tok);
            if !full {
                return;
            }
            for (i, t) in g.trargs(m.tr, &m.args).iter().enumerate() {
                let place = || {
                    if i == 0 {
                        crate::spans::self_type(g, m.tok)
                    } else {
                        m.tok
                    }
                };
                fx.piece_at(m.tok, place, |fx| {
                    let t = fx.nz(*t);
                    fx.wf(t, m.tok);
                });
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
                            fx.enter_wf_impl(&m);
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
                            fx.enter_wf_impl(&m);
                        }
                    },
                );
            }
        });
    }
}

/// `f(fx, i, out)` for all `i < n`, by several threads in batches of `N`, each with a list `out`; these in order. What
/// needs a constant evaluated or an alias resolved (`Fx::deferred`: `f` must then write nothing) is done afterwards by
/// one thread, because that memoises into shared tables; `before` gets the numbers of these first.
fn each<R: Send>(
    g: &'static G,
    fx: &mut Fx,
    threads: usize,
    n: usize,
    f: impl Fn(&mut fx::Fx, usize, &mut Vec<R>) + Sync,
    before: impl FnOnce(&[usize]),
) -> Vec<R> {
    const N: usize = 128;
    let l = par::map(
        threads.min(n / (4 * N) + 1),
        n.div_ceil(N),
        |_| Fx::new(g),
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
                    *fx = Fx::new(g);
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

/// `f()`; an error without a place is at `tok`.
fn placed<R>(tok: u32, f: impl FnOnce() -> R) -> R {
    guard(f).unwrap_or_else(|mut e| {
        if e.tok == 0 {
            e.tok = tok;
        }
        std::panic::resume_unwind(Box::new(e))
    })
}

/// Reads what the items of the crate declare, and checks it. What stands above is needed below:
///
/// 1. traits with their bounds, headers of impls, derived impls;
/// 2. associated types, bounds of structs and enums;
/// 3. fields, discriminants, layouts;
/// 4. signatures of fns;
/// 5. all checks that need the whole: impls that overlap, items that a trait asks for, bounds of types;
/// 6. `main` or the tests;
/// 7. constants and statics, lifetimes.
///
/// `G::ready` says how far this is, for those who ask from within a constant. `lib`: there is no `main`.
pub fn signatures(g: &'static G, threads: usize, lib: bool) {
    let mut fx = Fx::new(g);
    let own_traits = g.traits.len() as u32 > NBT;
    if own_traits {
        traits(g);
    }
    let impls = g.impls.slice(0, g.impls.len());
    let same_names = impl_headers(g, &mut fx, impls, threads);
    let first_derived = g.timpls.len();
    if g.core.0 != 0 {
        subt(" headers");
        g.alone(|| derives(g));
        subt(" derives");
    } else if let Some(a) = own_adts(g).iter().find(|a| a.der & 127 != 0) {
        fail(a.tok, "unsupported derive without our core");
    }
    what_drops(g);
    // Without any of these nothing depends on an impl, and most of what follows has nothing to do.
    let traits = own_traits || *g.mayd || *g.hc;

    *g.ready.get_mut() = 1;
    if traits {
        associated_types(g, &mut fx, impls);
    }
    *g.ready.get_mut() = 2;
    if traits {
        fx.alone(|fx| plain_heads(g, fx, impls));
    }
    plain_owners(g, &mut fx);
    adt_bounds(g, &mut fx);
    // What a constant means may depend on which impl goes before the other.
    let special = traits && g.feat(mac::SPECIAL);
    if special {
        overlaps(g, &mut fx);
    }
    subt("impls");

    fields(g, first_derived);
    layouts(g, threads, lib);
    *g.ready.get_mut() = 3;
    for a in own_adts(g) {
        g.alone(|| {
            if a.repr & attr::TRANSPARENT != 0 || a.repr & attr::SIMD != 0 && !a.is_enum() {
                attr::thin(g, a);
            }
            if a.repr & (attr::C | attr::PACKED) == attr::C | attr::PACKED {
                attr::aligned_within(g, a);
            }
        });
    }

    let mut fx = Fx::new(g);
    g.alone(|| collect::within_check(g));
    fn_signatures(g, &mut fx, threads);
    if g.bigs.load(Relaxed) {
        g.alone(|| big_signatures(g, lib));
    }
    *g.sigs.get_mut() = true;
    if traits {
        for i in g.base.timpls as usize..first_derived {
            fx.alone(|fx| fx.opaque_rets(&g.timpls[i]));
        }
    }
    if g.aliased.load(Relaxed) || !g.definers.lock().unwrap().is_empty() {
        fx.alone(|fx| fx::opaque::link(g, fx));
    }
    g.alone(|| g.check_dyns());
    g.alone(|| g.check_odds());
    subt("fnsigs");

    g.alone(|| cabi::check(g));
    if traits {
        self_by_value(g);
        if !special {
            overlaps(g, &mut fx);
        }
    }
    if !same_names.is_empty() {
        fx.alone(|fx| twins(g, fx, &same_names));
    }
    subt("overlaps");
    check_impls(g, &mut fx, first_derived, traits);
    check_types(g, &mut fx, traits);
    fx.alone(|fx| check_flat_bounds(g, fx));
    if !inside() && *g.main != NONE && g.mac.limit.load(Relaxed) == 0 {
        fail(0, "queries overflow the depth limit!");
    }

    let needs_std = fx.alone(|fx| entry::check(g, fx, lib)).unwrap_or(false);
    *g.nstr0.get_mut() = g.objs.len() as u32;
    constants(g, &mut fx, lib, needs_std, traits);
    subt("consts");
    g.alone(|| life::check(g));
    subt("lifetimes");
    // In a project objects of all crates lie side by side. A program has those that it reaches.
    *g.nstr1.get_mut() = if g.win.no == 0 {
        g.objs.len() as u32
    } else {
        g.base.objs
    };
}

/// The structs, enums and unions of this crate.
pub fn own_adts(g: &G) -> &[Adt] {
    g.adts.slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize)
}

/// Its constants and statics.
fn own_consts(g: &G) -> &[Konst] {
    g.consts.slice(g.base.consts as usize, g.consts.len() - g.base.consts as usize)
}

/// Reads the headers of all impls. Returns the items of one name in inherent impls that may be for the same type.
fn impl_headers(g: &'static G, fx: &mut Fx, impls: &[Impl], threads: usize) -> Vec<(Def, Def, u32)> {
    let link = |i: usize| {
        let im = &impls[i];
        if im.for_tok != 0 && !g.lost_impl(i) && !for_proj(g, im) {
            g.alone(|| link_impl(g, im));
        }
    };
    let deferred = std::cell::RefCell::new(vec![]);
    let clash = each(
        g,
        fx,
        threads,
        impls.len(),
        |fx, i, clash| {
            let im = &impls[i];
            let before = clash.len();
            let read = fx.reading(|fx| {
                fx.lf = 0;
                clash.truncate(before);
                if im.for_tok != 0 {
                    trait_impl(g, fx, im);
                } else {
                    inherent_impl(g, fx, im, clash);
                }
            });
            if read.is_none() {
                clash.truncate(before);
                if !fx.deferred {
                    g.lose_impl(i);
                }
                return;
            }
            if fx.lf != 0 || im.lt != 0 {
                g.note_life(LifeIn::Impl, i);
            }
        },
        |l| {
            // What the deferred ones run, for constants in their headers, may need the others.
            let mut l = l.iter().peekable();
            for i in 0..impls.len() {
                if l.next_if_eq(&&i).is_some() {
                    deferred.borrow_mut().push(i);
                } else {
                    link(i);
                }
            }
        },
    );
    let twins = fx.alone(|fx| cands(g, fx, &clash)).unwrap_or_default();
    for i in deferred.into_inner() {
        link(i);
    }
    twins
}

/// Finds out whether bodies must care about drops, `G::mayd`.
fn what_drops(g: &G) {
    // What core has to drop only matters to those who use it. What macros that are programs will write is not known.
    // The future of an `async fn` counts as one that has something to drop, which tells if it is kept until its scope
    // ends.
    if *g.mac.procs || g.syms.drops.lock().unwrap().iter().any(|s| g.leads(*s)) || g.syms.occurs("await") {
        *g.mayd.get_mut() = true;
    }
    if *g.dr && !g.base.dr {
        let drop = TItem {
            def: mkdef(d::FN, g.traits[DROP as usize].f0),
            tr: DROP,
            name: lex::s::FDROP,
            n: 0,
        };
        g.list_item(lex::s::FDROP, g.titems.push(drop));
    }
}

fn associated_types(g: &'static G, fx: &mut Fx, impls: &[Impl]) {
    for (i, im) in impls.iter().enumerate().filter(|x| x.1.for_tok != 0) {
        if g.lost_impl(i) {
            continue;
        }
        let read = fx.reading(|fx| {
            fx.lf = 0;
            impl_types(g, fx, im, im.id as usize);
        });
        if read.is_none() {
            g.lose_types(im);
        }
        if fx.lf != 0 {
            g.note_life(LifeIn::Impl, i);
        }
    }
}

/// `impl Bar<<Foo as T>::A>`: now it is known what type that is.
fn plain_owners(g: &'static G, fx: &mut Fx) {
    for x in std::mem::take(&mut *g.selfj.lock().unwrap()) {
        fx.alone(|fx| {
            fx.reset();
            if dk(x) == d::FN {
                let f = g.fns.at(di(x));
                (fx.p, fx.module) = (f.sig, f.module);
                f.self_ty = fx.nz(f.self_ty);
            } else {
                let c = g.consts.at(di(x));
                (fx.p, fx.module) = (c.tok, c.module);
                c.self_ty = fx.nz(c.self_ty);
            }
        });
    }
}

/// Reads the bounds of structs and enums.
fn adt_bounds(g: &'static G, fx: &mut Fx) {
    for i in g.base.adts as usize..g.adts.len() {
        let a = *g.adts.at(i);
        if a.np == 0 && a.wh == 0 {
            continue;
        }
        let mut l = vec![];
        fx.reading(|fx| {
            l.clear();
            fx.lf = 0;
            fx.enter_adt(&a);
            if a.wh != 0 {
                (fx.p, fx.own_adt) = (a.wh, i as u32);
                fx.where_bounds(&mut l);
                fx.own_adt = NONE;
            }
            fx.param_bounds(a.gt, &mut l, true);
        });
        if fx.lf != 0 {
            g.note_life(LifeIn::Adt, i);
        }
        if l.is_empty() {
            continue;
        }
        let x = g.adts.at(i);
        (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        // One without parameters that names a lifetime counts within the type, also if it never holds; any other is
        // looked at by itself.
        if a.np != 0 {
            *g.adtb.get_mut() = true;
            g.wfs.store(true, Relaxed);
        }
    }
}

/// Reads the types of all fields, and the discriminants of enums. The derived impls, from `first_derived` on, get the
/// bounds that depend on fields.
fn fields(g: &'static G, first_derived: usize) {
    // A constant that one of these needs may need others.
    for i in g.base.adts as usize..g.adts.len() {
        if g.reading(|| placed(g.adts[i].tok, || ceval::fields(g, i as u32))).is_none() {
            g.lose_adt(i);
        }
    }
    g.alone(|| occur_lifetimes(g));
    g.alone(|| occur(g));
    g.alone(|| finite(g));
    subt("fields");
    crate::derives::asks(g);
    if first_derived != g.timpls.len() {
        g.alone(|| derived_bounds(g, first_derived));
    }
    for a in own_adts(g).iter().filter(|a| a.nvariants != 0) {
        g.alone(|| discs(g, a));
    }
    subt("discs");
}

/// Lays all structs and enums out.
fn layouts(g: &'static G, threads: usize, lib: bool) {
    /// So many a thread takes at once.
    const FEW: usize = 32;
    let (first, n) = (g.base.adts as usize, own_adts(g).len());
    // One with an opaque type in it that a fn defines is laid out when that is known.
    let waits = |i: usize, a: &Adt| {
        if !g.aliased.load(Relaxed) {
            return false;
        }
        let own = if a.np == 0 {
            a.ty
        } else {
            g.intern_app(i as u32, &params(a.np))
        };
        let waits = g.has_opaque(own, 0);
        if waits {
            g.later.lock().unwrap().push(a.ty);
        }
        waits
    };
    // The bounds of such a type without parameters never hold.
    let vain =
        |a: &Adt| a.wh != 0 && a.np == 0 && g.fields.slice(a.f0 as usize, a.nf as usize).iter().any(|f| g.hasj(f.ty));
    // Those of a library go to its file, so their order matters.
    let threads = if lib { 1 } else { threads.min(n / 64 + 1) };
    let results = par::map(
        threads,
        n.div_ceil(FEW),
        |_| (),
        |_, k| {
            guard(|| {
                for i in first + k * FEW..first + n.min((k + 1) * FEW) {
                    let a = &g.adts[i];
                    let lay = || {
                        if waits(i, a) || vain(a) {
                            return;
                        }
                        if a.np == 0 {
                            laid(g, a.ty);
                        } else if a.is_enum() {
                            g.discs(i as u32);
                        }
                    };
                    g.alone(|| placed(a.tok, lay));
                }
            })
        },
    );
    for r in results {
        r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
    }
    if g.aliased.load(Relaxed) {
        g.unlaid(&g.later.lock().unwrap());
    }
    subt("layouts");
}

/// Have the impls what their traits ask for? Derived ones begin at `first_derived`.
fn check_impls(g: &'static G, fx: &mut Fx, first_derived: usize, traits: bool) {
    // What a trait says of its own is wrong there, not where an impl takes it.
    if traits {
        for i in g.base.atys as usize..g.atys.len() {
            let x = &g.atys[i];
            if x.hid != 0 && x.tr & OPAQUE == 0 && x.name != lex::s::IMPL {
                fx.alone(|fx| default_types(g, fx, x.tr));
            }
        }
    }
    for i in g.base.timpls as usize..first_derived {
        if !g.incoherent(g.timpls[i].tr) {
            fx.alone(|fx| fx.check_impl(i as u32, &g.timpls[i]));
        }
    }
    if g.feat(mac::CONSTT) {
        g.alone(|| fx::cond::places(g));
    }
    if g.feat(mac::STAGED) && !inside() {
        g.alone(|| attrform::staged(g));
    }
    subt("check impls");
    if first_derived != g.timpls.len() {
        derived_fields(g, fx, first_derived);
    }
    subt("derived fields");
}

/// Do types meet the bounds of what they are made of?
fn check_types(g: &'static G, fx: &mut Fx, traits: bool) {
    if g.packed.load(Relaxed) {
        for a in own_adts(g).iter().filter(|a| a.repr & attr::PACKED != 0 && a.tail != t::UNIT) {
            g.alone(|| packed_tail(g, a));
        }
    }
    // For core alone it is hardly ever needed; an alias of another crate may hide one.
    if !inside() {
        fx.alone(|fx| fx.open_decls());
    }
    if traits {
        well_formed(g, fx, *g.adtb && (g.wfs.load(Relaxed) || !g.only_std()));
    }
    if *g.mayd {
        drop_bounds(g, fx);
    }
    if traits && !inside() {
        for i in g.base.timpls as usize..g.timpls.len() {
            let im = &g.timpls[i];
            if im.nb != 0 {
                g.alone(|| g.no_cycle(im));
            }
        }
    }
    if g.lang[La::COERCE as usize] != 0 {
        fx.alone(|fx| coercions(g, fx));
    }
    copy_fields(g, fx);
    if g.unions.load(Relaxed) {
        unions(g, fx);
    }
    if *g.hc || g.packed.load(Relaxed) {
        copies(g, fx);
    }
}

/// Bounds without a parameter in them, `where u8: Tr`, must hold.
fn check_flat_bounds(g: &'static G, fx: &mut Fx) {
    let mut flats = std::mem::take(&mut *g.flats.lock().unwrap());
    flats.sort_by_key(|x| x.0);
    for (at, b) in flats {
        fx.reset();
        let args = fx.nz(b.args);
        if g.holds(b.tr, args, 0) {
            continue;
        }
        if b.tr & BIND != 0 {
            let (x, t) = g.pair(b.args);
            let of = g.tyname(g.intern(Tk::Proj(b.tr & !BIND, x)));
            fail(at, format!("type mismatch resolving `{of} == {}`", g.tyname(t)));
        }
        g.unmet(at, b.tr, args).raise();
    }
}

/// Evaluates the constants and statics, and checks them. `needs_std`: see `entry::check`.
fn constants(g: &'static G, fx: &mut Fx, lib: bool, needs_std: bool, traits: bool) {
    ceval::all(g);
    for c in own_consts(g) {
        g.alone(|| {
            if c.kind != 0 && c.ty >= t::NEVER && mods(c.ty) == 0 && g.lx(c.ty).un {
                fail(c.tok - 1, "static of uninhabited type");
            }
        });
    }
    if !g.marks.lock().unwrap().is_empty() {
        g.alone(|| attrform::later(g, lib));
    }
    if needs_std {
        g.lasts
            .lock()
            .unwrap()
            .push(CompileError::new(0, "using `fn main` requires the standard library"));
    }
    for &(c, n) in g.exports.lock().unwrap().iter() {
        if n == attr::ALLOCATOR && c & !attr::OWN >= g.base.consts {
            let c = &g.consts[(c & !attr::OWN) as usize];
            let tr = g.galloc_fn(0).map_or(0, |x| x.0);
            if !g.holds(tr, c.ty, 0) {
                g.unmet(c.tok + 1, tr, c.ty).raise();
            }
        }
    }
    if g.core.0 != 0 {
        let sync = g.lang[La::SYNC as usize];
        for c in own_consts(g) {
            if c.kind == 1 && !c.tls && has_init(g, c.tok) && !g.holds(sync, c.ty, 0) {
                let msg = format!("`{}` cannot be shared between threads safely", g.tyname(c.ty));
                g.fault(CompileError::new(c.tok + 1, msg));
            }
        }
    }
    if traits {
        for c in g.base.consts as usize..g.consts.len() {
            fx.alone(|fx| fx.check_const(c));
        }
    }
}
