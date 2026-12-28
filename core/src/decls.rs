//! What is declared, once names are known: types in signatures, fields, bounds and impls, and whether all of that is
//! allowed. `signatures` does it in order; bodies come after that, in `instances.rs` and `fx.rs`.
use crate::lex::Token;
use crate::{
    attr, attrform, cabi,
    ceval::{self, Evaluator},
    collect,
    derives::{copies, copy_fields, derived_bounds, derived_fields, derives},
    entry, fx,
    fx::{Fx, PutsOff},
    glob::{self, *},
    impls::{coercions, for_proj, impl_types, inherent_impl, link_impl, plain_heads, trait_impl},
    inside, lex, life,
    overlaps::{cands, overlaps, twins},
    structs::{discs, drop_bounds, finite, laid, occur, occur_lifetimes, packed_tail, unions},
    subt,
};
use std::{cell::RefCell, sync::atomic::Ordering::*};

/// Resolves some signatures and publishes their parameter lists. Returns the deferred ones.
pub fn sig_batch(g: &G, fx: &mut Fx, fs: impl Iterator<Item = FnId>, lazy: bool) -> Vec<FnId> {
    let mut out = Vec::with_capacity(1024);
    // Of each fn, where its parameters are there.
    let mut lists = vec![];
    let mut late = vec![];
    for f in fs {
        let before = (out.len(), fx.sigb.len(), fx.sigf.len());
        let read = fx.reading(|fx| {
            out.truncate(before.0);
            fx.reset_sig();
            fx.puts_off = if lazy {
                PutsOff::ConstantsAndAliases
            } else {
                PutsOff::Nothing
            };
            fx.deferred = false;
            fx.signature(f, &mut out);
        });
        if read.is_none() {
            out.truncate(before.0);
            if !fx.deferred {
                g.lose_fn(f);
            }
        }
        lists.push((f, before.0, out.len() - before.0));
        // It is read again, from the bounds that it had, and finds out again whether it leaks.
        if fx.deferred {
            late.push(f);
            let vis = &mut g.fns.at(f).vis;
            *vis = vis.leaking(false);
            if fx.sigf.last().is_some_and(|x| x.0 == f) {
                fx.sigf.pop();
            }
        }
    }
    fx.puts_off = PutsOff::Nothing;
    let all = g.add_list(&out);
    for (f, from, n) in lists {
        g.fns.at(f).params = all.part(from as u32, n as u32);
    }
    if !fx.sigf.is_empty() {
        let base = g.bounds.extend(&fx.sigb);
        for &(f, b, n) in &fx.sigf {
            let f = g.fns.at(f);
            (f.b0, f.nb) = (base.nth(b), n as u16);
        }
        fx.sigb.clear();
        fx.sigf.clear();
    }
    late
}
/// Reads the signature of `f`, for a constant that comes before all are read. That happens again later, with the same
/// result.
#[cold]
pub fn early_sig(g: &G, f: FnId) {
    if f < g.base.fns.max(NBF) {
        return;
    }
    thread_local! {
        /// Those that this thread is reading, each for the one before.
        static READING: RefCell<Vec<FnId>> = const { RefCell::new(vec![]) };
    }
    if READING.with(|all| all.borrow().contains(&f)) {
        let name = g.name(g.fns[f].name);
        fail(g.fns[f].sig, format!("cycle detected when computing the signature of `{name}`"));
    }
    struct Read;
    impl Drop for Read {
        fn drop(&mut self) {
            READING.with(|all| all.borrow_mut().pop());
        }
    }
    READING.with(|all| all.borrow_mut().push(f));
    let _read = Read;
    let mut fx = Evaluator::new(g);
    crate::image::within(g, g.fns[f].module, || sig_batch(g, &mut fx, f.run(1), false));
}

/// Reads the signatures of all fns. Aliases come first; whatever needs a constant evaluated comes last, as that may ask
/// for signatures.
fn fn_signatures(g: &G, fx: &mut Fx) {
    let own = g.own_fns().filter(|f| *f < g.dfn0.peek());
    fx.resolve_aliases();
    subt(" aliases");
    let late = sig_batch(g, fx, own, true);
    late_signatures(g, fx, late);
}

/// Those with constants. Each is finished before the next begins, as such a constant may read signatures too, also one
/// that has been read.
fn late_signatures(g: &G, fx: &mut Fx, late: Vec<FnId>) {
    for f in late {
        sig_batch(g, fx, f.run(1), false);
    }
}

/// Resolves supertraits and other bounds of trait `i`, and those on its associated types.
pub fn trait_bounds(g: &G, i: TraitId) {
    let t = *g.traits.at(i);
    if t.state != BoundsAre::Unread {
        return;
    }
    g.traits.at(i).state = BoundsAre::Reading;
    let mut fx = Evaluator::new(g);
    (fx.rlx, fx.szd, fx.sized) = (0, 0, false);
    fx.implied.clear();
    fx.enter_trait(i, &t);
    let mut l = vec![];
    let (t0, me) = (t, fx.identity(i));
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
        while let Tk::Proj(a, x) = g.kind(t) {
            if mods(t) != 0 || t.is_local() {
                return false;
            }
            let (of, x) = (g.atys[a].of.peek(), g.own_split(a, x).0);
            if t0.t0.run(t0.nt).any(|i| i == a) {
                return n > 0 && x == me;
            }
            let Some(tr) = of.as_trait() else { return false };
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
    if imp.iter().any(|b| b.tr == i) {
        fail(t.tok, format!("cycle detected when computing the super clauses of `{}`", g.name(t.name)));
    }
    sup.extend(imp);
    let na = sup.len() as u32;
    // And those on the associated types are as good as written there.
    let own = |b: &Bound| {
        let t = g.bself(b);
        if mods(t) != 0 || t.is_local() {
            return None;
        }
        match g.tys[t] {
            Tk::Proj(a, x) if t0.t0.run(t0.nt).any(|i| i == a) && x == me => Some(a),
            _ => None,
        }
    };
    let (its, rest): (Vec<Bound>, Vec<Bound>) = rest.into_iter().partition(|b| own(b).is_some());
    let own: Vec<(ATyId, Bound)> = its.into_iter().map(|b| (own(&b).unwrap(), b)).collect();
    sup.extend(rest);
    fx.param_bounds(t.gt, &mut sup, true);
    let x = g.traits.at(i);
    (x.b0, x.ns, x.na, x.nb, x.state, x.sized) =
        (g.bounds.extend(&sup), ns, na, sup.len() as u32, BoundsAre::Read, fx.sized);
    if let Some(m) = sup_cycle(g, i, i, i, &mut Default::default()) {
        let t = g.traits[m];
        fail(t.tok, format!("cycle detected when computing the super clauses of `{}`", g.name(t.name)));
    }
    // An alias holds for whatever has all of it.
    if t.is_alias() {
        let x = *x;
        let rlx = (fx.rlx & !fx.szd) & !1 | !x.sized as u64;
        let id = g.timpls.push(TImpl {
            shown: false,
            tr: i,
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
            par: Maybe::NONE,
        });
        g.list_impl(i, HEAD | g.head(t::PARAM0), id);
        return;
    }
    let (b0, nb) = (x.b0.nth(na), x.nb - na);
    for f in t.f0.run(t.nf) {
        let f = g.fns.at(f);
        (f.b0, f.nb) = (b0, nb as u16);
    }
    for c in t.c0.run(t.nc) {
        let c = g.consts.at(c);
        (c.b0, c.nb) = (b0, nb);
    }
    for a in t.t0.run(t.nt) {
        let x = g.atys[a].clone();
        if x.name == lex::s::IMPL {
            continue;
        }
        if x.np != 0 || g.tok(x.tok) != lex::k::SEMI {
            fx.gat_decl(i, a);
        }
        if own.iter().any(|x| x.0 == a) {
            let x = g.atys.at(a);
            let mut l = g.bounds.slice(x.b0, x.nb as usize).to_vec();
            l.extend(own.iter().filter(|x| x.0 == a).map(|x| x.1));
            (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        }
    }
}

/// Do the supertraits of trait `at`, as far as they are read, lead to `i`? The first trait of the cycle; `min` is that
/// of the way so far.
fn sup_cycle(
    g: &G,
    i: TraitId,
    at: TraitId,
    min: TraitId,
    seen: &mut std::collections::HashSet<TraitId, Bh>,
) -> Option<TraitId> {
    let t = g.traits[at];
    g.bounds
        .slice(t.b0, t.ns as usize)
        .iter()
        .filter_map(|b| b.tr.as_trait())
        .find_map(|tr| {
            if tr == i {
                return Some(min);
            }
            if !seen.insert(tr) {
                return None;
            }
            sup_cycle(g, i, tr, min.min(tr), seen)
        })
}

/// Reads the bounds of trait `i`, unless that is done or under way.
pub fn read_trait(g: &G, i: TraitId) {
    if g.reading(|| trait_bounds(g, i)).is_none() {
        g.lose_trait(i);
    }
}

fn traits(g: &G) {
    if g.is_core() {
        for i in 0..NBT.bits() {
            trait_bounds(g, TraitId::at(i));
        }
    }
    for i in g.own_traits() {
        read_trait(g, i);
    }
    // Objects of these ask for something, see `Fx::wf_object`.
    let own = g.traits.slice(g.base.traits, g.own_traits().len());
    let names_item = |t: &Trait| {
        let sup = g.bounds.slice(t.b0, t.ns as usize);
        t.np > 1 && sup.iter().any(|b| !b.tr.is_trait() && g.hasj(b.args))
    };
    if own.iter().any(names_item) {
        g.adtb.put(true);
        g.wfs.store(true, Relaxed);
    }
    fn all(g: &G, i: TraitId, at: TraitId, l: &mut Vec<(TraitId, TraitId)>) {
        let t = &g.traits[at];
        for b in g.bounds.slice(t.b0, t.ns as usize) {
            if let Some(tr) = b.tr.as_trait() {
                if g.traits[tr].is_alias() {
                    all(g, i, tr, l);
                } else {
                    l.push((tr, i));
                }
            }
        }
    }
    let below = g.left_below().flat_map(|l| &l.aliases);
    let library = if g.win.no == 0 {
        g.base.traits.row()
    } else {
        crate::shared::ground_len(9)
    };
    let mut stands = vec![];
    for i in (0..library).map(TraitId::new).chain(g.own_traits()).chain(below.copied()) {
        if g.traits[i].is_alias() {
            all(g, i, i, &mut stands);
        }
    }
    g.stands.tell(stands);
}

/// Is there a `=` before the `;` that ends the const whose `:` is at `q`?
pub fn has_init(g: &G, mut q: u32) -> bool {
    loop {
        match g.tok(q).kind() {
            lex::k::EQ | lex::k::GE | lex::k::SHREQ => return true,
            lex::k::SEMI => return false,
            lex::k::LP | lex::k::LB => q += g.tok(q).payload(),
            _ => {}
        }
        q += 1;
    }
}

/// Rejects items of traits that need `Self` to be `Sized` where it may not be; for bodies see `Fx::check_unsized`.
fn self_by_value(g: &G) {
    for i in g.own_traits() {
        g.alone(|| {
            let t = g.traits[i];
            if t.nt != 0 && !inside() {
                fx::gat::lent_by_self(g, i);
            }
            if g.self_sized(i) || g.in_core(t.module) {
                return;
            }
            let no = |tk| fail(tk, "the size for values of type `Self` cannot be known at compilation time");
            for f in g.fns.slice(t.f0, t.nf as usize).iter().filter(|f| !f.sized) {
                let params = g.list(f.params);
                let as_values = f.has_body() && !g.feat(Feature::UnsizedFnParams);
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
fn default_types(g: &G, fx: &mut Fx, tr: TraitId) {
    /// `t` with `new` in the place of `old`, as one of the types in a trait reference.
    fn put(g: &G, t: Ty, old: Ty, new: Ty) -> Ty {
        if t == old {
            return new;
        }
        match g.kind(t) {
            Tk::Tuple(a) if mods(t) == 0 => {
                g.intern_tuple(&g.list(a).iter().map(|t| put(g, *t, old, new)).collect::<Vec<_>>())
            }
            _ => t,
        }
    }
    let t = g.traits[tr];
    for it in t.t0.run(t.nt) {
        let x = g.atys[it].clone();
        let Some(new) = x.hid.get() else {
            continue;
        };
        // Behind the `=`.
        let at = g.skip_eq(x.tok).map_or(x.tok - 1, |q| q + 1);
        fx.enter_wf(BoundId::default(), 0, None, at);
        fx.assume_self(tr);
        fx.assume_all(g.bounds.slice(t.b0, t.nb as usize));
        let args = if x.np == 0 {
            fx.identity(tr)
        } else {
            fx.assume_all(g.bounds.slice(x.w0, x.nw as usize));
            let own: Vec<Ty> = (0..x.np as u32).map(|i| Ty::param(t.np as u32 + i)).collect();
            g.intern_tuple(&[fx.identity(tr), g.intern_tuple(&own)])
        };
        let me = g.intern(Tk::Proj(it, args));
        let nobody_knows = new == t::PARAM0 && !g.self_sized(tr);
        if !x.rlx && (nobody_knows || g.lacking(new) || fx.unsized_(new)) {
            fail(at, format!("the size for values of type `{}` cannot be known at compilation time", g.tyname(new)));
        }
        let real = fx.nz(new);
        fx.wf(real, at);
        for b in g.bounds.slice(x.b0, x.nb as usize) {
            let a = fx.nz(put(g, b.args, me, new));
            fx.demand(b.tr, a, at);
        }
    }
}

/// Checks that types outside of bodies meet the bounds of the structs and enums they apply (if `full`), that the traits
/// of which they name associated types are implemented, and that the bounds of items meet those of the traits in them.
fn well_formed(g: &G, fx: &mut Fx, full: bool) {
    // Hardly any trait asks for something other than its supertraits.
    let ask = |t: &Trait| t.nb > t.ns;
    // What is asked of an associated type of a trait of its own may lead back to where it is asked.
    let knot = |b: &Bound| {
        let t = g.bself(b);
        mods(t) == 0 && matches!(g.itself(t), Some(Tk::Proj(i, _)) if i >= g.base.atys)
    };
    let more = full
        || g.traits.slice(g.base.traits, g.own_traits().len()).iter().any(ask)
        || g.bounds
            .slice(g.base.bounds, g.bounds.len() - g.base.bounds.row())
            .iter()
            .any(|b| match b.tr.as_trait() {
                Some(tr) => ask(&g.traits[tr]) || knot(b) || g.hasj(b.args),
                None => b.tr.as_item().is_some_and(|it| g.atys[it].asks_of_own()),
            });
    let j = |t: &Ty| *t != Ty::NONE && g.hasj(*t);
    let own = g.all(&g.atys).map(|i| &g.atys[i]).any(|x| x.sized || x.nw != 0);
    for (it, a, tk) in std::mem::take(&mut *g.gats.lock().unwrap()) {
        fx.alone(|fx| {
            fx.enter_wf(BoundId::default(), 0, None, tk);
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
    for i in g.own_fns() {
        fx.alone(|fx| {
            let f = &g.fns[i];
            let l = g.list(f.params);
            // A body looks at the types itself, but not at what associated types ask for.
            let a = if full {
                l.iter()
                    .chain([&f.ret, &f.self_ty])
                    .any(|t| *t != Ty::NONE && !t.base().is_prim())
            } else {
                (!f.has_body() || own) && l.iter().chain([&f.ret]).any(j)
            };
            let b = more && f.nb != 0;
            if !(a || b) {
                return;
            }
            fx.enter_wf(BoundId::default(), 0, Some(f), f.sig);
            fx.cur = Some(i);
            if a {
                for (i, t) in l.iter().chain([&f.ret]).enumerate() {
                    if *t != Ty::NONE {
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
                    .slice(ImplId::default(), g.impls.len())
                    .iter()
                    .find(|m| g.items(m).iter().any(|x| x.1 == i.def()))
                    .map_or(f.sig, |m| m.ty_tok)
            };
            if a && f.self_ty != Ty::NONE {
                fx.piece_at(f.sig, around, |fx| {
                    let t = fx.nz(f.self_ty);
                    fx.wf(t, f.sig);
                });
            }
            if b {
                fx.wf_bounds(f.b0, f.nb as u32, f.sig);
            }
        });
    }
    for i in g.own_adts() {
        fx.alone(|fx| {
            let a = &g.adts[i];
            let l = g.fields.slice(a.f0, a.nf as usize);
            if a.np == 0 && a.wh != 0 && l.iter().any(|f| j(&f.ty)) {
                return;
            } // its bounds never hold
            if !(full || more && a.nb != 0 || l.iter().any(|f| j(&f.ty))) {
                return;
            }
            fx.enter_wf_adt(i);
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
        for i in g.own_consts() {
            fx.alone(|fx| {
                let c = &g.consts[i];
                if c.kind == ConstKind::Static && c.ty.peek() != Ty::NONE {
                    fx.enter_wf(BoundId::default(), 0, None, c.tok + 1);
                    fx.wf(c.ty.peek(), c.tok + 1);
                }
            });
        }
    }
    if more {
        for i in g.own_traits() {
            fx.alone(|fx| {
                let t = &g.traits[i];
                if t.nb == 0 && !t.t0.run(t.nt).any(|a| g.atys[a].nb != 0) {
                    return;
                }
                fx.enter_wf(BoundId::default(), 0, None, t.tok - 1);
                // What is wrong with the bounds may show here already, where nobody knows a place.
                glob::moved(
                    0,
                    || t.tok - 1,
                    || {
                        fx.assume_self(i);
                        fx.assume_all(g.bounds.slice(t.b0, t.nb as usize));
                    },
                );
                fx.wf_bounds(t.b0, t.nb, t.tok - 1);
                for x in g.atys.slice(t.t0, t.nt as usize) {
                    // One that stands for `impl Trait` in a fn names the parameters of that.
                    if let Some(f) = Some(x.name).filter(|n| *n == lex::s::IMPL).and_then(|_| g.fn_around(t, x)) {
                        let f = &g.fns[f];
                        fx.assume_all(g.bounds.slice(f.b0, f.nb as usize));
                    }
                    fx.assume_all(g.bounds.slice(x.w0, x.nw as usize));
                    fx.wf_bounds(x.b0, x.nb, x.tok - 1);
                }
            });
        }
    }
    for i in g.own_timpls() {
        fx.alone(|fx| {
            let m = g.timpls[i];
            if m.neg || !(full || more && m.nb != 0) || g.incoherent(m.tr) {
                return;
            }
            let t = g.traits[m.tr];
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
                let it = t.t0.nth(k as u32);
                fx.piece_at(
                    m.tok,
                    || g.given_at(&m, it),
                    |fx| {
                        if g.atys[it].np != 0 {
                            fx.enter_wf_impl(&m);
                            fx.gat_impl(i, &m, it);
                        }
                        if v.is_none() {
                            return;
                        } // inherited, or not needed
                        let x = &g.atys[it];
                        let own = if x.name == lex::s::IMPL {
                            g.fn_around(&t, x)
                                .map_or(Def::NONE, |f| g.iitems[(m.items + f.behind(t.f0)) as usize].def())
                        } else {
                            Def::NONE
                        };
                        if own.is_some() {
                            let f = &g.fns[FnId::of(own)];
                            fx.assume_all(g.bounds.slice(f.b0, f.nb as usize));
                        }
                        let t = fx.nz(v.ty());
                        fx.wf(t, m.tok);
                        if own.is_some() || x.np != 0 {
                            fx.enter_wf_impl(&m);
                        }
                    },
                );
            }
        });
    }
}

/// `f(fx, i, out)` for all `i < n`. What needs a constant evaluated or an alias resolved (`Fx::deferred`: `f` must then
/// write nothing) comes after the others; `before` gets the numbers of these first.
fn each<R>(
    g: &G,
    fx: &mut Fx,
    n: usize,
    f: impl Fn(&mut fx::Fx, usize, &mut Vec<R>),
    before: impl FnOnce(&[usize]),
) -> Vec<R> {
    let (mut out, mut late) = (vec![], vec![]);
    let mut own = Fx::new(g);
    for i in 0..n {
        let r = guard(|| {
            (own.puts_off, own.deferred) = (PutsOff::ConstantsAndAliases, false);
            f(&mut own, i, &mut out);
        });
        if own.deferred {
            late.push(i);
        }
        if let Err(e) = r {
            // What went wrong after a wrong guess does not count.
            if !own.deferred {
                e.raise();
            }
            own = Fx::new(g);
        }
    }
    fx.puts_off = PutsOff::Nothing;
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
    let exports: Vec<LinkedBits> = g.exports.lock().unwrap().iter().map(|e| e.0).collect();
    let public =
        |sig: u32| (sig.saturating_sub(7)..sig).any(|q| g.tok(q) == kw(s::PUB) && g.tok(q + 1).kind() != k::LP);
    let last = g.crates.last().map_or(0, |c| c.tok);
    for i in g.own_fns() {
        let f = &g.fns[i];
        if !f.has_body() || f.np != 0 || !f.home.is_own() || f.self_ty != Ty::NONE || f.derived() || f.sig < last {
            continue;
        }
        let named = || {
            g.files
                .cuts
                .iter()
                .filter(|c| c.base >= last)
                .any(|c| (c.base..c.base + c.n).any(|q| q != f.sig - 1 && g.tok(q) == g.tok(f.sig - 1)))
        };
        if !(exports.contains(&i.into()) || if lib { public(f.sig) } else { named() }) {
            continue;
        }
        for t in g.list(f.params).iter().chain([&f.ret]) {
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
pub fn signatures(g: &G, lib: bool) {
    let mut fx = Fx::new(g);
    let own_traits = g.traits.len() > NBT.row();
    let impls = g.impls.all();
    if own_traits {
        traits(g);
    }
    let same_names = impl_headers(g, &mut fx, impls);
    let first_derived = TImplId::new(g.timpls.len());
    if g.has_our_core() {
        subt(" headers");
        g.alone(|| derives(g));
        subt(" derives");
    } else if let Some(a) = own_adts(g).iter().find(|a| a.der & 127 != 0) {
        fail(a.tok, "unsupported derive without our core");
    }
    what_drops(g);
    // Without any of these nothing depends on an impl, and most of what follows has nothing to do.
    let traits = own_traits || g.mayd.peek() || g.hc.peek();

    g.ready.put(1);
    if traits {
        associated_types(g, &mut fx, impls);
    }
    g.ready.put(2);
    if traits {
        fx.alone(|fx| plain_heads(g, fx, impls));
    }
    plain_owners(g, &mut fx);
    adt_bounds(g, &mut fx);
    // What a constant means may depend on which impl goes before the other.
    let special = traits && g.feat(Feature::MinSpecialization);
    if special {
        overlaps(g, &mut fx);
    }
    subt("impls");

    fields(g, first_derived);
    layouts(g);
    g.ready.put(3);
    for a in own_adts(g) {
        g.alone(|| {
            if a.repr & attr::TRANSPARENT != 0 || a.repr & attr::SIMD != 0 {
                attr::thin(g, a);
            }
            if a.repr & (attr::C | attr::PACKED) == attr::C | attr::PACKED {
                attr::aligned_within(g, a);
            }
        });
    }

    let mut fx = Fx::new(g);
    g.alone(|| collect::within_check(g));
    fn_signatures(g, &mut fx);
    if g.bigs.load(Relaxed) {
        g.alone(|| big_signatures(g, lib));
    }
    g.sigs.put(true);
    if traits {
        for i in g.own_timpls().take_while(|i| *i < first_derived) {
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
    if !inside() && g.main.peek().is_some() && g.mac.limit.load(Relaxed) == 0 {
        fail(0, "queries overflow the depth limit!");
    }

    let needs_std = fx.alone(|fx| entry::check(g, fx, lib)).unwrap_or(false);
    g.nstr0.put(g.objs.len() as u32);
    constants(g, &mut fx, lib, needs_std, traits);
    subt("consts");
    g.alone(|| life::check(g));
    subt("lifetimes");
    // In a project objects of all crates lie side by side. A program has those that it reaches.
    g.nstr1.put(if g.win.no == 0 {
        g.objs.len() as u32
    } else {
        g.base.objs
    });
}

/// The structs, enums and unions of this crate.
pub fn own_adts(g: &G) -> &[Adt] {
    g.adts.slice(g.base.adts, g.own_adts().len())
}

/// Its constants and statics.
fn own_consts(g: &G) -> &[Konst] {
    g.consts.slice(g.base.consts, g.own_consts().len())
}

/// How far the headers of impls are. They are read behind the bounds of traits, but for a constant in such a bound: it
/// may call what an impl has, if other impls fulfil the bounds of that.
#[derive(Default)]
pub enum HeadersOfImpls {
    #[default]
    Unread,
    /// They were needed early.
    Early(EarlyImpls),
    /// They are being read, or all have been.
    Begun,
}
impl HeadersOfImpls {
    /// Now all are read. Those that were read early are the result.
    fn begin(&mut self) -> EarlyImpls {
        let early = match self {
            HeadersOfImpls::Early(early) => early.clone(),
            HeadersOfImpls::Unread | HeadersOfImpls::Begun => EarlyImpls::default(),
        };
        *self = HeadersOfImpls::Begun;
        early
    }
}
#[derive(Default, Clone)]
pub struct EarlyImpls {
    /// Which have been read, by their number in `G::impls`; empty if none has.
    read: Vec<bool>,
    /// The items whose name was taken: owner, name, item.
    clash: Vec<(Ty, u32, Def)>,
}

/// A constant is evaluated while the bounds of traits are read. Reads the headers of all impls, but for those that need
/// a constant themselves, or a trait whose bounds are just being read.
#[cold]
pub fn impls_early(g: &G) {
    {
        let mut state = g.headers.lock().unwrap();
        if !matches!(*state, HeadersOfImpls::Unread) {
            return;
        }
        *state = HeadersOfImpls::Begun;
    }
    let impls = g.impls.all();
    let mut early = EarlyImpls { read: vec![false; impls.len()], clash: vec![] };
    let mut fx = Fx::new(g);
    for (i, im) in impls.iter().enumerate() {
        (fx.puts_off, fx.deferred) = (PutsOff::Constants, false);
        let read = guard(|| impl_header(g, &mut fx, i, im, &mut early.clash));
        early.read[i] = !fx.deferred;
        if let Err(e) = read {
            // What went wrong after a wrong guess does not count.
            if !fx.deferred {
                e.raise();
            }
            fx = Fx::new(g);
        }
    }
    for i in (0..impls.len()).filter(|i| early.read[*i]) {
        link_header(g, impls, i);
    }
    *g.headers.lock().unwrap() = HeadersOfImpls::Early(early);
}

/// Reads the header of impl `i`, which is `im`, unless that has to wait (`Fx::deferred`).
fn impl_header(g: &G, fx: &mut Fx, i: usize, im: &Impl, clash: &mut Vec<(Ty, u32, Def)>) {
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
}

/// Lets others find impl `i`, whose header has been read, if it is one of a trait.
fn link_header(g: &G, impls: &[Impl], i: usize) {
    let im = &impls[i];
    if im.for_tok != 0 && !g.lost_impl(i) && !for_proj(g, im) {
        g.alone(|| link_impl(g, im));
    }
}

/// Reads the headers of all impls that have not been read early. Returns the items of one name in inherent impls that
/// may be for the same type.
fn impl_headers(g: &G, fx: &mut Fx, impls: &[Impl]) -> Vec<(Def, Def, u32)> {
    let early = g.headers.lock().unwrap().begin();
    let is_early = |i: usize| early.read.get(i).is_some_and(|read| *read);
    let deferred = std::cell::RefCell::new(vec![]);
    let mut clash = early.clash;
    clash.extend(each(
        g,
        fx,
        impls.len(),
        |fx, i, clash| {
            if !is_early(i) {
                impl_header(g, fx, i, &impls[i], clash);
            }
        },
        |l| {
            // What the deferred ones run, for constants in their headers, may need the others.
            let mut l = l.iter().peekable();
            for i in 0..impls.len() {
                if l.next_if_eq(&&i).is_some() {
                    deferred.borrow_mut().push(i);
                } else if !is_early(i) {
                    link_header(g, impls, i);
                }
            }
        },
    ));
    let twins = fx.alone(|fx| cands(g, fx, &clash)).unwrap_or_default();
    for i in deferred.into_inner() {
        link_header(g, impls, i);
    }
    twins
}

/// Finds out whether bodies must care about drops, `G::mayd`.
fn what_drops(g: &G) {
    // What core has to drop only matters to those who use it. What macros that are programs will write is not known.
    // The future of an `async fn` counts as one that has something to drop, which tells if it is kept until its scope
    // ends.
    if g.mac.procs.peek() || g.syms.drops.lock().unwrap().iter().any(|s| g.leads(*s)) || g.syms.occurs("await") {
        g.mayd.put(true);
    }
    if g.dr.peek() && !g.base.dr {
        let drop = TItem { def: g.traits[DROP].f0.def(), tr: DROP, name: lex::s::FDROP, n: 0 };
        g.list_item(lex::s::FDROP, g.titems.push(drop));
    }
}

fn associated_types(g: &G, fx: &mut Fx, impls: &[Impl]) {
    for (i, im) in impls.iter().enumerate().filter(|x| x.1.for_tok != 0) {
        if g.lost_impl(i) {
            continue;
        }
        let read = fx.reading(|fx| {
            fx.lf = 0;
            impl_types(g, fx, im, im.id);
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
fn plain_owners(g: &G, fx: &mut Fx) {
    for x in std::mem::take(&mut *g.selfj.lock().unwrap()) {
        fx.alone(|fx| {
            fx.reset();
            match dk(x) {
                d::FN => {
                    let f = g.fns.at(FnId::of(x));
                    (fx.p, fx.module) = (f.sig, f.module);
                    f.self_ty = fx.nz(f.self_ty);
                }
                d::CONST => {
                    let c = g.consts.at(ConstId::of(x));
                    (fx.p, fx.module) = (c.tok, c.module);
                    c.self_ty = fx.nz(c.self_ty);
                }
                // A type: only an impl of a trait has some, so that is an error, which is told already.
                kind => assert_eq!(kind, d::ATYPE),
            }
        });
    }
}

/// Reads the bounds of structs and enums.
fn adt_bounds(g: &G, fx: &mut Fx) {
    for i in g.own_adts() {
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
                (fx.p, fx.own_adt) = (a.wh, Some(i));
                fx.where_bounds(&mut l);
                fx.own_adt = None;
            }
            fx.param_bounds(a.gt, &mut l, true);
        });
        if fx.lf != 0 {
            g.note_life(LifeIn::Adt, i.row());
        }
        if l.is_empty() {
            continue;
        }
        let x = g.adts.at(i);
        (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
        // One without parameters that names a lifetime counts within the type, also if it never holds, and is asked
        // where the type is used.
        g.adtb.put(true);
        g.wfs.store(true, Relaxed);
    }
}

/// Reads the types of all fields, and the discriminants of enums. The derived impls, from `first_derived` on, get the
/// bounds that depend on fields.
fn fields(g: &G, first_derived: TImplId) {
    // A constant that one of these needs may need others.
    for i in g.own_adts() {
        if g.reading(|| placed(g.adts[i].tok, || crate::fields::need(g, i))).is_none() {
            g.lose_adt(i);
        }
    }
    g.alone(|| occur_lifetimes(g));
    g.alone(|| occur(g));
    g.alone(|| finite(g));
    subt("fields");
    crate::derives::asks(g);
    if first_derived.row() != g.timpls.len() {
        g.alone(|| derived_bounds(g, first_derived));
    }
    for a in own_adts(g).iter().filter(|a| a.nvariants != 0) {
        g.alone(|| discs(g, a));
    }
    subt("discs");
}

/// Lays all structs and enums out.
fn layouts(g: &G) {
    let adts = g.own_adts();
    // One with an opaque type in it that a fn defines is laid out when that is known.
    let waits = |i: AdtId, a: &Adt| {
        if !g.aliased.load(Relaxed) {
            return false;
        }
        let own = if a.np == 0 {
            a.ty
        } else {
            g.intern_app(i, &params(a.np))
        };
        let waits = g.has_opaque(own, 0);
        if waits {
            g.later.lock().unwrap().push(a.ty);
        }
        waits
    };
    // The bounds of such a type without parameters never hold.
    let vain = |a: &Adt| a.wh != 0 && a.np == 0 && g.fields.slice(a.f0, a.nf as usize).iter().any(|f| g.hasj(f.ty));
    for i in adts.clone() {
        let a = &g.adts[i];
        let lay = || {
            if waits(i, a) || vain(a) {
                return;
            }
            if a.np == 0 {
                laid(g, a.ty);
            } else if a.is_enum() {
                g.discs(i);
            }
        };
        g.alone(|| placed(a.tok, lay));
    }
    if g.aliased.load(Relaxed) {
        g.unlaid(&g.later.lock().unwrap());
    }
    subt("layouts");
}

/// Have the impls what their traits ask for? Derived ones begin at `first_derived`.
fn check_impls(g: &G, fx: &mut Fx, first_derived: TImplId, traits: bool) {
    // What a trait says of its own is wrong there, not where an impl takes it.
    if traits {
        for i in g.own_atys() {
            let x = &g.atys[i];
            if x.hid.get().is_some() && !x.of.peek().is_opaque() {
                fx.alone(|fx| default_types(g, fx, x.of.peek().expect_trait()));
            }
        }
    }
    for i in g.own_timpls().take_while(|i| *i < first_derived) {
        if !g.incoherent(g.timpls[i].tr) {
            fx.alone(|fx| fx.check_impl(i, &g.timpls[i]));
        }
    }
    if g.feat(Feature::ConstTraitImpl) {
        g.alone(|| fx::cond::places(g));
    }
    if g.feat(Feature::StagedApi) && !inside() {
        g.alone(|| attrform::staged(g));
    }
    subt("check impls");
    if first_derived.row() != g.timpls.len() {
        derived_fields(g, fx, first_derived);
    }
    subt("derived fields");
}

/// Do types meet the bounds of what they are made of?
fn check_types(g: &G, fx: &mut Fx, traits: bool) {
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
        well_formed(g, fx, g.adtb.peek() && (g.wfs.load(Relaxed) || !g.only_std()));
    }
    if g.mayd.peek() {
        drop_bounds(g, fx);
    }
    if traits && !inside() {
        for i in g.own_timpls() {
            let im = &g.timpls[i];
            if im.nb != 0 {
                g.alone(|| placed(im.tok, || g.no_cycle(im)));
            }
        }
    }
    if g.lang[La::COERCE as usize].peek() != 0 {
        fx.alone(|fx| coercions(g, fx));
    }
    copy_fields(g, fx);
    if g.unions.load(Relaxed) {
        unions(g, fx);
    }
    if g.hc.peek() || g.packed.load(Relaxed) {
        copies(g, fx);
    }
}

/// Bounds without a parameter in them, `where u8: Tr`, must hold.
fn check_flat_bounds(g: &G, fx: &mut Fx) {
    let mut flats = std::mem::take(&mut *g.flats.lock().unwrap());
    flats.sort_by_key(|x| x.0);
    for (at, b) in flats {
        fx.alone(|fx| placed(at, || check_flat_bound(g, fx, at, b)));
    }
}

fn check_flat_bound(g: &G, fx: &mut Fx, at: u32, b: Bound) {
    fx.reset();
    let args = fx.nz(b.args);
    if g.holds(b.tr, args, 0) {
        return;
    }
    if !b.tr.is_trait() {
        let (x, t) = g.pair(b.args);
        let of = g.tyname(g.intern(Tk::Proj(b.tr.expect_item(), x)));
        fail(at, format!("type mismatch resolving `{of} == {}`", g.tyname(t)));
    }
    g.unmet(Written::at(at), b.tr.expect_trait(), args).raise();
}

/// Evaluates the constants and statics, and checks them. `needs_std`: see `entry::check`.
fn constants(g: &G, fx: &mut Fx, lib: bool, needs_std: bool, traits: bool) {
    ceval::all(g);
    for c in own_consts(g) {
        g.alone(|| {
            if c.kind.is_static() && c.ty.peek() >= t::NEVER && mods(c.ty.peek()) == 0 && g.lx(c.ty.peek()).un {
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
    // Not with the list locked: an error may be raised here.
    let exports = g.exports.lock().unwrap().clone();
    for (c, n) in exports {
        if n == crate::linknames::ALLOCATOR && c.expect_static() >= g.base.consts {
            let c = &g.consts[c.expect_static()];
            let tr = g.galloc_fn(0).map_or(COPY, |x| x.0);
            if !g.holds(tr.into(), c.ty.peek(), 0) {
                g.unmet(Written::at(c.tok + 1), tr, c.ty.peek()).raise();
            }
        }
    }
    if g.has_our_core() {
        let sync = g.lang_tr(La::SYNC);
        for c in own_consts(g) {
            if c.kind == ConstKind::Static && !c.tls && has_init(g, c.tok) && !g.holds(sync.into(), c.ty.peek(), 0) {
                let msg = format!("`{}` cannot be shared between threads safely", g.tyname(c.ty.peek()));
                g.fault(CompileError::new(c.tok + 1, msg));
            }
        }
    }
    if traits {
        for c in g.own_consts() {
            fx.alone(|fx| fx.check_const(c));
        }
    }
}
