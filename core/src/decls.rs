//! What is declared, once names are known: types in signatures, fields, bounds and impls, and whether all of that is
//! allowed. `signatures` does it in order; bodies come after that, in `instances.rs` and `fx.rs`.
use crate::lex::Token;
use crate::{
    attr, attrform, cabi,
    ceval, collect,
    derives::{copies, copy_fields, derived_bounds, derives},
    door::rows::{puts_constant_off, without_constants, Rows},
    entry, fx,
    glob::{self, *},
    impls::{coercions, for_proj, impl_types, inherent_impl, link_impl, plain_heads, trait_impl},
    inside, lex, life,
    overlaps::{cands, overlaps},
    structs::{discs, drop_bounds, finite, laid, occur, occur_lifetimes, packed_tail, unions},
    subt,
};
use crate::{fail::gather, impls::has_row};
use std::{cell::RefCell, sync::atomic::Ordering::*};

/// Reads the signature of `f`, for a constant that comes before all are read. That happens again later, with the same
/// result.
#[cold]
pub fn early_sig(g: &G, f: FnId) {
    if f < g.base.fns.max(NBF) {
        return;
    }
    // Others may be reading this row.
    if puts_constant_off() {
        fail(g.fns[f].sig, "this signature is not read yet");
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
    crate::image::within(g, g.fns[f].module, || Rows::new(g).signature(f));
}

/// Reads the signatures of all fns, and the aliases, also those that nobody uses. What needs a constant evaluated comes
/// last, as that may ask for signatures.
fn fn_signatures(g: &G, threads: usize) {
    let mut rows = Rows::new(g);
    let mut late = vec![];
    let fns: Vec<FnId> = g.own_fns().filter(|f| *f < g.dfn0.peek()).collect();
    for f in &fns {
        gather(g, || rows.opaques_of_result(*f));
    }
    g.opaques_made.put(true);
    // Most of the work is the text, which several threads share.
    if threads > 1 {
        let shares: Vec<&[FnId]> = fns.chunks(32).collect();
        let known = g.wrong.lock().unwrap().len();
        crate::par::map(threads, shares.len(), |_| Rows::new(g), |rows, i| {
            shares[i].iter().for_each(|f| rows.read_signature(*f))
        });
        // What they have noted comes in the order of the text, whoever was first.
        g.wrong.lock().unwrap()[known..].sort_by_key(|wrong| wrong.tok);
    }
    for f in fns {
        gather(g, || {
            if without_constants(|| rows.signature(f)).is_none() {
                late.push(f)
            }
        });
    }
    for f in late {
        gather(g, || rows.signature(f));
    }
    for a in g.own_aliases() {
        // What is wrong in an alias when its constant runs is an error only where the alias is used.
        if let Err(error) = guard(|| alias(g, &mut rows, a)) {
            if !error.is_of_run {
                gather(g, || error.raise())
            }
        }
    }
}
/// Makes a row for each `impl` in what an alias or an associated type of an impl stands for, so that whoever reads that
/// finds it.
fn opaque_in_aliases(g: &G) {
    let enter = |mut q: u32, row: &dyn Fn(u32) -> AType| {
        while !matches!(g.tok(q).kind(), lex::k::SEMI | lex::k::EOF) {
            if g.tok(q) == lex::kw(lex::s::IMPL) {
                g.atys.add(row(q));
                g.aliased.store(true, Relaxed);
            }
            q += 1;
        }
    };
    for a in g.own_aliases() {
        let x = &g.aliases[a];
        let alias = Some(a).filter(|_| x.np != 0);
        enter(x.tok, &|q| AType { alias: alias.into(), ..AType::opaque(Maybe::NONE, Giver::Alias, q, StandsBits::ALIAS) });
    }
    if !(g.feat(Feature::ImplTraitInAssocType) || inside()) {
        return;
    }
    for im in g.impls.all().iter().filter(|im| im.for_tok != 0) {
        for item in g.items(im).iter().filter(|item| dk(item.1) == d::ATYPE) {
            let stands = Stands::Impl(im.id).into();
            enter(g.type_at[di(item.1)], &|q| AType::opaque(Maybe::NONE, Giver::Alias, q, stands));
        }
    }
}
/// How many parameters the items without a name have that stand for `impl Trait` in the results of a trait's fns: those
/// of the fn.
fn unnamed_items(g: &G) {
    for tr in g.own_traits() {
        let x = &g.traits[tr];
        for it in x.t0.run(x.nt).filter(|it| g.atys[*it].name == lex::s::IMPL) {
            let Some(f) = g.fn_around(x, &g.atys[it]) else { continue };
            let sig = g.fns[f].sig;
            let named = if g.fns[f].gt == 0 { 0 } else { g.generics(g.fns[f].gt, |_, _| {}).0 };
            let params = (g.fns[f].gt & !GC).max(1)..sig + g.tok(sig).payload();
            let params = if g.fns[f].gt == 0 { sig..params.end } else { params };
            let unnamed = params.filter(|q| g.tok(*q) == lex::kw(lex::s::IMPL)).count() as u32;
            g.atys.at(it).np = named + unnamed;
        }
    }
}
fn alias(g: &G, rows: &mut Rows, a: AliasId) {
    let x = &g.aliases[a];
    if x.state.peek() == AliasIs::Unread {
        x.ty.set(rows.alias(a));
        x.state.set(AliasIs::Read);
    }
}

/// Resolves supertraits and other bounds of trait `i`, and those on its associated types.
pub fn trait_bounds(g: &G, i: TraitId) {
    let t = *g.traits.at(i);
    if t.state != BoundsAre::Unread {
        return;
    }
    g.traits.at(i).state = BoundsAre::Reading;
    /// After an error it is as if nobody had asked.
    struct Reading<'g>(&'g G, TraitId);
    impl Drop for Reading<'_> {
        fn drop(&mut self) {
            let x = self.0.traits.at(self.1);
            if x.state == BoundsAre::Reading {
                x.state = BoundsAre::Unread;
            }
        }
    }
    let _reading = Reading(g, i);
    let mut rows = Rows::new(g);
    let row = rows.trait_(i);
    if row.implied.iter().any(|b| b.tr == i) {
        fail(t.tok, format!("cycle detected when computing the super clauses of `{}`", g.name(t.name)));
    }
    let mut all = row.supers;
    let ns = all.len() as u32;
    all.extend(row.implied);
    let na = all.len() as u32;
    all.extend(row.others);
    let own = row.of_items;
    let x = g.traits.at(i);
    (x.b0, x.ns, x.na, x.nb, x.state, x.sized) =
        (g.bounds.extend(&all), ns, na, all.len() as u32, BoundsAre::Read, row.is_sized);
    if let Some(m) = sup_cycle(g, i, i, i, &mut Default::default()) {
        let t = g.traits[m];
        fail(t.tok, format!("cycle detected when computing the super clauses of `{}`", g.name(t.name)));
    }
    // An alias holds for whatever has all of it.
    if t.is_alias() {
        let x = *x;
        let rlx = row.relaxed & !1 | !x.sized as u64;
        let me = g.on_self(t::PARAM0, &params(t.np)[1..]);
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
            written: Maybe::NONE,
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
            let row = rows.item(a);
            let x = g.atys.at(a);
            (x.b0, x.nb, x.rlx) = (g.bounds.extend(&row.bounds), row.bounds.len() as u32, row.relaxed);
            let needs = &row.needs.bounds;
            (x.w0, x.nw) = (g.bounds.extend(needs), needs.len() as u32);
            x.sized = row.needs_size_of_self;
            if let Some(default) = row.value {
                g.gate(x.tok, "associated_type_defaults");
                x.hid.set(Some(default));
            }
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
    trait_bounds(g, i);
}

fn traits(g: &G) {
    if g.is_core() {
        for i in 0..NBT.bits() {
            trait_bounds(g, TraitId::at(i));
        }
    }
    for i in g.own_traits() {
        gather(g, || read_trait(g, i));
        let state = &mut g.traits.at(i).state;
        if *state == BoundsAre::Unread {
            // It has an error, and stays without bounds.
            *state = BoundsAre::Read;
        }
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
        let t = g.traits[i];
        if t.nt != 0 && !inside() {
            fx::gat::lent_by_self(g, i);
        }
        if g.self_sized(i) || g.in_core(t.module) {
            continue;
        }
        let no = |tk| fail(tk, "the size for values of type `Self` cannot be known at compilation time");
        for f in g.fns.slice(t.f0, t.nf as usize).iter().filter(|f| !f.sized) {
            let params = g.list(f.params);
            let as_values = f.has_body() && !g.feat(Feature::UnsizedFnParams);
            for (i, ty) in params.iter().chain([&f.ret]).enumerate() {
                if g.holds_self(*ty, as_values) {
                    let start = crate::spans::sig_type(g, f.sig, i as u32);
                    // The part of the type that asks for it.
                    let part = guard(|| {
                        let adt = fx::sizes::needs_self(g, *ty)?;
                        (start..g.skip_ty(start)).find(|q| fx::sizes::is_application(g, *q, adt, "Self"))
                    });
                    no(part.ok().flatten().unwrap_or(start));
                }
            }
        }
    }
}

/// `f(rows, i, out)` for all `i < n`. What needs a constant evaluated comes after the others; `before` gets the numbers
/// of these first.
fn each<R>(
    n: usize,
    rows: &mut Rows,
    f: impl Fn(&mut Rows, usize, &mut Vec<R>),
    before: impl FnOnce(&[usize]),
) -> Vec<R> {
    let (mut out, mut late) = (vec![], vec![]);
    let g = rows.g();
    for i in 0..n {
        gather(g, || {
            if without_constants(|| f(rows, i, &mut out)).is_none() {
                late.push(i);
            }
        });
    }
    before(&late);
    for i in late {
        gather(g, || f(rows, i, &mut out));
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

/// Something is wrong with what is declared: no code will be made. What asks the rows as a whole would find what only
/// follows from that, so all that is left to do is to look at each declaration by itself, and then at the bodies.
#[cold]
fn what_else_is_wrong(g: &G) {
    if g.ready.peek() < 3 {
        g.ready.put(3);
        fn_signatures(g, 1);
    }
    g.sigs.put(true);
    if !g.feat(Feature::MinSpecialization) && !inside() {
        gather(g, || overlaps(g));
    }
    gather(g, || check_impls(g, 1));
    gather(g, || life::check(g));
}
/// Whether bodies can be looked at after an error in a declaration. What an opaque type of an alias is they say only
/// together.
pub fn has_readable_bodies(g: &G) -> bool {
    !g.aliased.load(Relaxed) && g.definers.lock().unwrap().is_empty()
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
/// `G::ready` says how far this is, for those who ask from within a constant. `lib`: there is no `main`. `threads`: so
/// many share the check of what is declared.
pub fn signatures(g: &G, lib: bool, threads: usize) {
    opaque_in_aliases(g);
    unnamed_items(g);
    let own_traits = g.traits.len() > NBT.row();
    let impls = g.impls.all();
    if own_traits {
        traits(g);
    }
    impl_headers(g, impls);
    let first_derived = TImplId::new(g.timpls.len());
    if g.has_our_core() {
        subt(" headers");
        gather(g, || derives(g));
        subt(" derives");
    } else if let Some(a) = own_adts(g).iter().find(|a| a.der & 127 != 0) {
        fail(a.tok, "unsupported derive without our core");
    }
    what_drops(g);
    // Without any of these nothing depends on an impl, and most of what follows has nothing to do.
    let traits = own_traits || g.mayd.peek() || g.hc.peek();

    g.ready.put(1);
    if traits {
        associated_types(g, impls);
    }
    g.ready.put(2);
    if traits {
        gather(g, || plain_heads(g, impls));
    }
    gather(g, || plain_owners(g));
    adt_bounds(g);
    // What a constant means may depend on which impl goes before the other.
    let special = traits && g.feat(Feature::MinSpecialization);
    if special {
        overlaps(g);
    }
    subt("impls");

    fields(g, first_derived);
    if g.broken.peek() {
        return what_else_is_wrong(g);
    }
    layouts(g);
    g.ready.put(3);
    for a in own_adts(g) {
        if a.repr & attr::TRANSPARENT != 0 || a.repr & attr::SIMD != 0 {
            attr::thin(g, a);
        }
        if a.repr & (attr::C | attr::PACKED) == attr::C | attr::PACKED {
            attr::aligned_within(g, a);
        }
    }

    collect::within_check(g);
    fn_signatures(g, threads);
    if g.broken.peek() {
        return what_else_is_wrong(g);
    }
    if g.bigs.load(Relaxed) {
        big_signatures(g, lib);
    }
    g.sigs.put(true);
    if traits {
        let mut has_unnamed = false;
        for i in g.own_timpls().take_while(|i| *i < first_derived) {
            has_unnamed |= fx::opaque::given_by_fns(g, i);
        }
        g.has_unnamed.put(has_unnamed);
    }
    if g.aliased.load(Relaxed) || !g.definers.lock().unwrap().is_empty() {
        fx::opaque::link(g);
    }
    g.check_dyns();
    g.check_odds();
    subt("fnsigs");

    cabi::check(g);
    if traits {
        self_by_value(g);
        if !special {
            overlaps(g);
        }
    }
    subt("overlaps");
    check_impls(g, threads);
    check_types(g);
    if !inside() && g.main.peek().is_some() && g.mac.limit.load(Relaxed) == 0 {
        fail(0, "queries overflow the depth limit!");
    }

    let needs_std = entry::check(g, lib);
    g.nstr0.put(g.objs.len() as u32);
    constants(g, lib, needs_std);
    subt("consts");
    life::check(g);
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
    let mut rows = Rows::new(g);
    for (i, im) in impls.iter().enumerate() {
        early.read[i] = without_constants(|| impl_header(g, &mut rows, i, im, &mut early.clash)).is_some();
    }
    for i in (0..impls.len()).filter(|i| early.read[*i]) {
        link_header(g, impls, i);
    }
    *g.headers.lock().unwrap() = HeadersOfImpls::Early(early);
}

/// Reads the header of impl `i`, which is `im`.
fn impl_header(g: &G, rows: &mut Rows, i: usize, im: &Impl, clash: &mut Vec<(Ty, u32, Def)>) {
    if im.for_tok != 0 {
        trait_impl(g, rows, im);
    } else {
        inherent_impl(g, rows, im, clash);
    }
    g.note_life(LifeIn::Impl, i);
}

/// Lets others find impl `i`, whose header has been read, if it is one of a trait.
fn link_header(g: &G, impls: &[Impl], i: usize) {
    let im = &impls[i];
    if im.for_tok != 0 && has_row(g, im) && !for_proj(g, im) {
        link_impl(g, im);
    }
}

/// Reads the headers of all impls that have not been read early.
fn impl_headers(g: &G, impls: &[Impl]) {
    let early = g.headers.lock().unwrap().begin();
    let is_early = |i: usize| early.read.get(i).is_some_and(|read| *read);
    let deferred = RefCell::new(vec![]);
    let mut clash = early.clash.clone();
    clash.extend(each(
        impls.len(),
        &mut Rows::new(g),
        |rows, i, clash| {
            if !is_early(i) {
                impl_header(g, rows, i, &impls[i], clash);
            }
        },
        |late| {
            // What the deferred ones run, for constants in their headers, may need the others.
            for i in (0..impls.len()).filter(|i| !late.contains(i) && !is_early(*i)) {
                link_header(g, impls, i);
            }
            deferred.borrow_mut().extend_from_slice(late);
        },
    ));
    cands(g, &clash);
    for i in deferred.into_inner() {
        link_header(g, impls, i);
    }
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

fn associated_types(g: &G, impls: &[Impl]) {
    let mut rows = Rows::new(g);
    for im in impls.iter().filter(|im| im.for_tok != 0 && has_row(g, im)) {
        gather(g, || impl_types(g, &mut rows, im, im.id));
    }
}

/// `impl Bar<<Foo as T>::A>`: now it is known what type that is.
fn plain_owners(g: &G) {
    for x in std::mem::take(&mut *g.selfj.lock().unwrap()) {
        match dk(x) {
            d::FN => {
                let f = g.fns.at(FnId::of(x));
                f.self_ty = g.settled(f.self_ty);
            }
            d::CONST => {
                let c = g.consts.at(ConstId::of(x));
                c.self_ty = g.settled(c.self_ty);
            }
            // A type: only an impl of a trait has some, so that is an error, which is told already.
            kind => assert_eq!(kind, d::ATYPE),
        }
    }
}

/// Reads the bounds of structs and enums.
fn adt_bounds(g: &G) {
    let mut rows = Rows::new(g);
    for i in g.own_adts() {
        let a = g.adts[i];
        if a.np == 0 && a.wh == 0 {
            continue;
        }
        gather(g, || {
            let l = rows.bounds_of_type(i);
            if !l.is_empty() {
                let x = g.adts.at(i);
                (x.b0, x.nb) = (g.bounds.extend(&l), l.len() as u32);
            }
        });
    }
}

/// Reads the types of all fields, and the discriminants of enums. The derived impls, from `first_derived` on, get the
/// bounds that depend on fields.
fn fields(g: &G, first_derived: TImplId) {
    // A constant that one of these needs may need others.
    for i in g.own_adts() {
        gather(g, || placed(g.adts[i].tok, || crate::fields::need(g, i)));
        // One whose list can't be read has none.
        g.adts.at(i).state = FieldsAre::Read;
    }
    gather(g, || {
        occur_lifetimes(g);
        occur(g);
        finite(g);
    });
    subt("fields");
    gather(g, || crate::derives::asks(g));
    if first_derived.row() != g.timpls.len() {
        gather(g, || derived_bounds(g, first_derived));
    }
    for a in own_adts(g).iter().filter(|a| a.nvariants != 0) {
        gather(g, || discs(g, a));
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
        placed(a.tok, lay);
    }
    if g.aliased.load(Relaxed) {
        g.unlaid(&g.later.lock().unwrap());
    }
    subt("layouts");
}

/// Do the impls fit their traits, and the types the bounds of what they are made of?
fn check_impls(g: &G, threads: usize) {
    // Those of std are right.
    if !inside() && !g.old.making {
        g.wrong_declarations(threads).into_iter().for_each(|wrong| g.note_wrong(wrong));
    }
    if g.feat(Feature::ConstTraitImpl) {
        fx::cond::places(g);
    }
    if g.feat(Feature::StagedApi) && !inside() {
        attrform::staged(g);
    }
    subt("check impls");
}

/// Drop, `Copy`, unions and coercions.
fn check_types(g: &G) {
    if g.packed.load(Relaxed) {
        for a in own_adts(g).iter().filter(|a| a.repr & attr::PACKED != 0 && a.tail != t::UNIT) {
            crate::fail::gather(g, || packed_tail(g, a));
        }
    }
    if g.mayd.peek() {
        drop_bounds(g);
    }
    // Those of std are right.
    if g.lang[La::COERCE as usize].peek() != 0 && !g.old.making {
        coercions(g);
    }
    copy_fields(g);
    if g.unions.load(Relaxed) {
        unions(g);
    }
    if g.hc.peek() || g.packed.load(Relaxed) {
        copies(g);
    }
}

/// Evaluates the constants and statics, and checks them. `needs_std`: see `entry::check`.
fn constants(g: &G, lib: bool, needs_std: bool) {
    ceval::all(g);
    for c in own_consts(g) {
        if c.kind.is_static() && c.ty.peek() >= t::NEVER && mods(c.ty.peek()) == 0 && g.lx(c.ty.peek()).un {
            fail(c.tok - 1, "static of uninhabited type");
        }
    }
    if !g.marks.lock().unwrap().is_empty() {
        attrform::later(g, lib);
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
                CompileError::new(c.tok + 1, msg).raise();
            }
        }
    }
}
