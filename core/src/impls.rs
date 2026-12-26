//! The headers of impls: `trait_impl` and `inherent_impl` read one, `link_impl` lets others find it.
use crate::{
    attr, collect,
    decls::has_init,
    fx,
    glob::{self, *},
    inside, lex, load, mac,
    overlaps::twice_at,
};

/// An impl of a trait of another crate must be for a type of this one: some type in the trait reference, with no type
/// parameter before it that is not within another type.
pub fn adt_no(g: &G, t: Ty) -> Option<u32> {
    match g.tys[(t & BASE) as usize] {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if mods(t) == 0 => Some(a),
        _ => None,
    }
}

fn orphan(g: &G, tr: u32, args: Ty, im: &Impl) {
    let (tk, neg) = (im.ty_tok, im.neg);
    // What the compiler implements itself is dealt with where that is known.
    if tr >= g.base.traits {
        return;
    }
    let l = g.trargs(tr, &args);
    let adt = |t: Ty| match g.tys[(t & BASE) as usize] {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(a),
        _ => None,
    };
    if tr < NBT && !(neg && !g.in_core(*g.root)) && !adt(l[0]).is_some_and(|a| a < g.base.adts) {
        return;
    }
    if g.is_auto(tr)
        && adt(l[0]).is_none() | (mods(l[0]) != 0)
        && !matches!(g.tys[(l[0] & BASE) as usize], Tk::Param(_))
    {
        fail(
            tk,
            format!(
                "cross-crate traits with a default impl, like `{}`, can only be implemented for a struct/enum type",
                g.name(g.traits[tr as usize].name)
            ),
        );
    }
    // Is that parameter a constant?
    let consts = |i: u32| {
        let (mut n, mut r) = (0, false);
        g.generics(im.gt, |_, q| {
            r |= n == i && g.tok(q - 1) == lex::kw(lex::s::CONST);
            n += 1;
        });
        r
    };
    for t in l {
        // `&T` and `Box<T>` are as local as `T`.
        let mut t = *t;
        loop {
            t = if mods(t) != 0 {
                let (k, i) = g.deref(t);
                if k > MUTREF {
                    break;
                }
                i
            } else {
                match g.tys[t as usize] {
                    Tk::App(a, l, _) if g.funda(a) && a < g.base.adts => g.tylist[l as usize],
                    _ => break,
                }
            };
        }
        if mods(t) != 0 {
            continue;
        }
        match g.tys[t as usize] {
            _ if adt(t).is_some_and(|a| a >= g.base.adts) => return,
            Tk::Dyn(d, _, _) if g.shape(d).0 != NONE && g.shape(d).0 >= g.base.traits => return,
            // What it is may be the parameter itself.
            Tk::Proj(it, a) if g.opaque(it) && g.hasp(a) => fail(
                tk,
                "type parameter of an opaque type must be \
                covered by another type when it appears before the first local type",
            ),
            Tk::Param(i) if !consts(i) => fail(
                tk,
                format!(
                    "type parameter {} must be used as the type parameter for some \
                    local type: only traits defined in the current crate can be implemented for a type parameter",
                    i + 1
                ),
            ),
            _ => {}
        }
    }
    fail(tk, "only traits defined in the current crate can be implemented for types defined outside of the crate");
}

/// Resolves the header of a trait impl and matches its items with the trait's. `link_impl` does the rest.
pub fn trait_impl(g: &'static G, fx: &mut fx::Fx, im: &Impl) {
    use lex::{k, kw, s};
    fx.reset();
    (fx.p, fx.module, fx.self_ty) = (im.for_tok + 1, im.module, NONE);
    let np = if im.gt != 0 { fx.generics(im.gt, 0, false).1 } else { 0 };
    fx.enter_impl(im, NONE, 0);
    let ty = fx.ty_unsized();
    fx.self_ty = ty;
    let q = fx.p;
    if g.tok(q) & 63 != k::LC && g.tok(q) != kw(s::WHERE) {
        fail(q, "expected `{`");
    }
    fx.p = im.ty_tok;
    let Bound { tr, args } = fx.trait_ref(ty);
    if fx.constrained() {
        fail(im.ty_tok, "associated item constraints are not allowed here");
    }
    if g.traits[tr as usize].spec == 3 {
        fail(im.ty_tok, format!("expected trait, found trait alias `{}`", g.name(g.traits[tr as usize].name)));
    }
    if g.traits[tr as usize].lang == La::TSIZED as u8 + 1 {
        fail(im.ty_tok, "explicit impls for the `Sized` trait are not permitted");
    }
    if g.traits[tr as usize].lang == La::UNSIZE as u8 + 1 {
        fail(im.ty_tok, "explicit impls for the `Unsize` trait are not permitted");
    }
    if g.traits[tr as usize].lang == La::TRANSMUTE as u8 + 1 {
        fail(im.ty_tok, "explicit impls for the `TransmuteFrom` trait are not permitted");
    }
    if g.fn_ptr_trait(tr) {
        fail(im.ty_tok, "explicit impls for the `FnPtr` trait are not permitted");
    }
    if g.innate(tr).is_some() {
        fail(
            im.ty_tok,
            format!("explicit impls for the `{}` trait are not permitted", g.name(g.traits[tr as usize].name)),
        );
    }
    if tr > CLONE && tr < DROP && !g.in_core(im.module) && g.own(im.ty_tok) {
        if !g.feat(mac::UNBOXED) {
            fail(
                im.ty_tok,
                format!("manual implementations of `{}` are experimental", g.name(g.traits[tr as usize].name)),
            );
        }
        g.needs(im.ty_tok, mac::FNTR);
    }
    if fx.p != im.for_tok {
        fail(fx.p, "expected `for`");
    }
    if !fx.deferred && !g.hasj(args) {
        orphan(g, tr, args, im);
    }
    fx.enter_impl(im, tr, args);
    fx.p = q;
    let mut l = vec![];
    (fx.rlx, fx.szd) = (0, 0);
    fx.impl_bounds(im.gt, &mut l);
    if fx.deferred {
        return;
    }
    if !g.settled(args, np, &l) {
        fail(im.gt & !GC, "an impl's type parameter must appear in its trait or type");
    }
    let t = g.traits[tr as usize];
    let name = || g.name(t.name);
    if im.uns && im.neg {
        fail(im.ty_tok, "negative impls cannot be unsafe");
    }
    if (im.uns || im.neg) && name() == "Freeze" && g.in_core(t.module) {
        g.gate(im.ty_tok, "freeze_impls");
    }
    let dangles = (im.gt != 0 || im.uns) && (im.uns && !t.uns || tr == DROP && !im.uns) && dangle(g, im);
    if dangles && !im.uns {
        fail(im.ty_tok, "requires an `unsafe impl` declaration due to `#[may_dangle]` attribute");
    }
    if im.uns && !t.uns && !dangles {
        fail(im.ty_tok, format!("implementing the trait `{}` is not unsafe", name()));
    }
    if !im.uns && t.uns && !im.neg {
        fail(im.ty_tok, format!("the trait `{}` requires an `unsafe impl` declaration", name()));
    }
    if im.neg && im.n != 0 {
        let x = g.items(im)[0].1;
        fail(
            match dk(x) {
                d::FN => g.fns[di(x)].sig - 1,
                d::CONST => g.consts[di(x)].tok,
                _ => di(x) as u32 - 1,
            },
            "negative impls cannot have any items",
        );
    }
    if t.spec & 4 != 0 && im.n != 0 {
        fail(im.ty_tok, "impls for marker traits cannot contain items");
    }
    if im.neg && tr == DROP {
        fail(im.ty_tok, "negative `Drop` impls are not supported");
    }
    if im.konst && !t.konst {
        fail(im.ty_tok, format!("const `impl` for trait `{}` which is not `const`", name()));
    }
    let own = t.tok != 0 && g.own(t.tok);
    if own && g.feat(mac::IMPLR) && !collect::may_impl(g, &t, im.module) {
        fail(im.ty_tok, format!("trait `{}` cannot be implemented here: its `impl` restriction says where", name()));
    }
    if im.part {
        if g.is_auto(tr) {
            fail(im.ty_tok, "impls of auto traits cannot be default");
        }
        // In it the type has the trait, whoever implements it.
        l.push(Bound { tr, args });
    }
    let id = im.id;
    let mut items = vec![0; (t.nf + t.nc + t.nt) as usize];
    let b0 = g.bounds.extend(&l);
    for &(n, x, _) in g.items(im) {
        let tx = {
            let e = g.names.get(TROWN | tr, n);
            if dk(x) == d::ATYPE {
                e.ty
            } else {
                e.val
            }
        };
        let at = || match dk(x) {
            d::FN => g.fns[di(x)].sig - 1,
            d::CONST => g.consts[di(x)].tok - 1,
            d::ATYPE => di(x) as u32 - 1,
            _ => im.ty_tok,
        };
        if tx == 0 || dk(tx) != dk(x) {
            fail(at(), format!("`{}` is not a member of trait `{}`", g.name(n), g.name(t.name)));
        }
        if (dk(tx) == d::CONST || dk(tx) == d::FN && g.fns[di(tx)].inl & collect::NEWFN != 0) && collect::older(g, tx) {
            collect::stable(g, tx, at());
        }
        match dk(x) {
            d::FN => {
                if g.feat(mac::FINALF) && collect::is_final(g, g.fns[di(tx)].sig) {
                    fail(
                        at(),
                        format!(
                            "cannot override `{}` because it already has a `final` definition in the trait",
                            g.name(n)
                        ),
                    );
                }
                let track = g.fns[di(tx)].track;
                let f = g.fns.at(di(x));
                f.track |= track;
                (f.self_ty, f.igt, f.b0, f.nb, f.tr) = (ty, im.gt, b0, l.len() as u16, IMPLF | id);
            }
            d::CONST => {
                let c = g.consts.at(di(x));
                (c.self_ty, c.igt, c.b0, c.nb, c.tr, c.np) = (ty, im.gt, b0, l.len() as u32, IMPLF | id, np);
            }
            _ => {}
        }
        let slot = &mut items[g.iitem(tx, tr) as usize];
        if *slot != 0 {
            fail(
                match dk(x) {
                    d::FN => g.fns[di(x)].sig - 1,
                    d::CONST => g.consts[di(x)].tok - 1,
                    _ => twice_at(g, im.ty_tok, n),
                },
                format!("duplicate definitions with name `{}`", g.name(n)),
            );
        }
        *slot = x;
    }
    let nc = if im.neg {
        items.fill(0);
        0
    } else {
        t.nc
    };
    // Of a crate with specialization `inherit` asks what is missing.
    let spec = g.feat(mac::SPECIAL);
    // Not what is `where Self: Sized`, perhaps: see `Fx::check_impl`.
    let may = |mut q: u32| {
        while !matches!(g.tok(q) & 63, lex::k::SEMI | lex::k::LC | lex::k::EOF) {
            if g.tok(q) == lex::tok(lex::k::IDENT, s::SIZED) {
                return true;
            }
            q += 1;
        }
        false
    };
    if !im.neg && !spec {
        if tr == DROP && items[..t.nf as usize].iter().all(|x| *x == 0) {
            fail(im.ty_tok, "not all trait items implemented, missing: `drop`");
        }
        for i in 0..nc {
            let c = &g.consts[(t.c0 + i) as usize];
            if items[(t.nf + i) as usize] == 0
                && (!has_init(g, c.tok) || collect::bodiless(g, mkdef(d::CONST, t.c0 + i), im.ty_tok))
            {
                fail(im.ty_tok, format!("not all trait items implemented, missing: `{}`", g.name(c.name)));
            }
        }
        for i in 0..t.nt {
            if items[(t.nf + t.nc + i) as usize] == 0
                && g.atys[(t.t0 + i) as usize].name != s::IMPL
                && g.atys[(t.t0 + i) as usize].hid == 0
                && !may(g.atys[(t.t0 + i) as usize].tok)
            {
                fail(
                    im.ty_tok,
                    format!("not all trait items implemented, missing: `{}`", g.name(g.atys[(t.t0 + i) as usize].name)),
                );
            }
        }
        for i in 0..t.nf {
            let f = &g.fns[(t.f0 + i) as usize];
            if items[i as usize] == 0
                && (f.body == 0 && !may(f.sig)
                    || f.body != 0
                        && *g.staged > g.old.modules
                        && collect::bodiless(g, mkdef(d::FN, t.f0 + i), im.ty_tok))
            {
                fail(im.ty_tok, format!("not all trait items implemented, missing: `{}`", g.name(f.name)));
            }
        }
    }
    if !im.neg && !im.part && tr < g.base.traits && *g.staged > g.old.modules {
        if let Some(l) = collect::one_of(g, tr) {
            if !(0..t.nf).any(|i| items[i as usize] != 0 && l.contains(&g.fns[(t.f0 + i) as usize].name)) {
                fail(
                    im.ty_tok,
                    format!(
                        "not all trait items implemented, missing one of: {}",
                        l.iter().map(|n| format!("`{}`", g.name(*n))).collect::<Vec<_>>().join(", ")
                    ),
                );
            }
        }
    }
    let mut dfl = false;
    let l0 = if im.neg {
        vec![]
    } else {
        g.dflts.lock().unwrap().clone()
    };
    if !l0.is_empty() {
        let marks: Vec<Def> = items
            .iter()
            .map(|&x| {
                (x != 0
                    && l0.contains(&match dk(x) {
                        d::FN => g.fns[di(x)].sig,
                        d::CONST => g.consts[di(x)].tok,
                        _ => di(x) as u32,
                    })) as Def
            })
            .collect();
        dfl = marks.contains(&1);
        if dfl {
            items.extend(&marks);
        }
    }
    // Associated types keep their token until `impl_types`; those that are not given are the default.
    for (i, x) in items[(t.nf + t.nc) as usize..(t.nf + t.nc + t.nt) as usize]
        .iter_mut()
        .enumerate()
    {
        *x = if *x == 0 && !spec && !im.neg {
            g.default_type(t.t0 + i as u32, args, np)
        } else {
            0
        };
    }
    fx.rlx &= !fx.szd;
    if fx.rlx != 0 {
        let l1 = g.trargs(tr, &args);
        for t in l1 {
            fx.sized_args(*t, &l, im.ty_tok, false);
        }
        if !inside() {
            fx.open_head(tr, l1, &l, im.ty_tok);
        }
    }
    let head = HEAD | g.head(g.trargs(tr, &args)[0]);
    g.timpls.set(
        id as usize,
        TImpl {
            tr,
            args,
            np,
            b0,
            nb: l.len() as u32,
            items: g.iitems.extend(&items),
            next: head,
            tok: im.ty_tok,
            neg: im.neg,
            part: im.part,
            konst: im.konst || g.in_core(im.module) && !inside(),
            rlx: fx.rlx,
            dfl,
            par: 0,
        },
    );
}

/// Is trait impl `im` for an associated type? What that is has to be known before anything can find the impl.
pub fn for_proj(g: &G, im: &Impl) -> bool {
    let x = &g.timpls[im.id as usize];
    let t = g.trargs(x.tr, &x.args)[0];
    mods(t) == 0 && matches!(g.tys[t as usize], Tk::Proj(..))
}

/// `plain_head` for all of them. What is in one may depend on others, as in `impl A<<X as B<Self>>::T> for S`, where
/// `X` is `B<S>` if another impl makes `S` an `A<Y>`.
pub fn plain_heads(g: &'static G, fx: &mut fx::Fx, impls: &[Impl]) {
    let mut todo: Vec<(&Impl, Ty)> = impls
        .iter()
        .filter(|im| im.for_tok != 0)
        .map(|im| (im, g.timpls[im.id as usize].args))
        .filter(|x| g.hasj(x.1))
        .collect();
    let asked = g.sels.len();
    // Until that is known nobody finds such an impl.
    for (im, args) in &todo {
        let x = g.timpls.at(im.id as usize);
        let mut l = g.trargs(x.tr, args).to_vec();
        for t in l.iter_mut().skip(1) {
            if g.hasj(*t) && !g.hasp(*t) {
                *t = t::NEVER;
            }
        }
        if l.len() > 1 {
            x.args = g.intern_tuple(&l);
        }
    }
    while !todo.is_empty() {
        let (n, mut bad) = (todo.len(), None);
        todo.retain(|(im, args)| match guard(|| plain_head(g, fx, im, *args)) {
            Ok(()) => false,
            Err(e) => {
                bad.get_or_insert(e);
                true
            }
        });
        if todo.len() == n {
            std::panic::resume_unwind(Box::new(bad.unwrap()));
        }
        g.select_again(asked);
    }
}

/// Puts in place of the associated types in the header of trait impl `im`, whose types are `args`, what they are.
fn plain_head(g: &'static G, fx: &mut fx::Fx, im: &Impl, args: Ty) {
    let x = g.timpls.at(im.id as usize);
    fx.reset();
    fx.module = im.module;
    if im.gt != 0 {
        fx.generics(im.gt, 0, false);
    }
    fx.enter_impl(im, NONE, 0);
    fx.p = im.for_tok + 1;
    let new = for_proj(g, im);
    if new && x.tr == DROP {
        fail(im.ty_tok, "the `Drop` trait may only be implemented for local structs and enums");
    }
    x.args = fx.nz(args);
    if g.hasj(x.args) && g.hasp(x.args) {
        // One of a type with parameters, as far as the bounds of the impl tell.
        let t = fx.head_as_bound(x);
        if t & LOCAL == 0 {
            x.args = t;
        }
    }
    orphan(g, x.tr, x.args, im);
    let ty = g.trargs(x.tr, &x.args)[0];
    for &(_, i, _) in g.items(im) {
        match dk(i) {
            d::FN => g.fns.at(di(i)).self_ty = ty,
            d::CONST => g.consts.at(di(i)).self_ty = ty,
            _ => {}
        }
    }
    if new {
        x.next = HEAD | g.head(ty);
        link_impl(g, im);
    }
}

/// Enters trait impl `im` in the list of the trait and the outermost constructor of its `Self`, which `trait_impl` has
/// left in `next`. An impl for the opaque type of an alias is one for the type behind it, too: instances know only
/// that.
pub fn reveal_impls(g: &'static G) {
    let others = g.oimpls.lock().unwrap().clone();
    for i in others
        .into_iter()
        .map(|i| i as usize)
        .chain(g.base.timpls as usize..g.timpls.len())
    {
        let x = g.timpls[i];
        if !g.hasj(x.args) || x.neg || x.part {
            continue;
        }
        let old = glob::show(true);
        let a = guard(|| g.subst(x.args, &(0..t::params()).map(|i| t::PARAM0 + i).collect::<Vec<Ty>>()));
        glob::show(old);
        let a = a.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
        // Others are found as they are.
        let head = |a: &Ty| g.head(g.trargs(x.tr, a)[0]);
        if head(&a) == head(&x.args) {
            continue;
        }
        let id = g.timpls.push(TImpl { args: a, ..x });
        g.list_impl(x.tr, HEAD | g.head(g.trargs(x.tr, &a)[0]), id);
    }
}

pub fn link_impl(g: &'static G, im: &Impl) {
    let x = g.timpls.at(im.id as usize);
    // Nothing implements a trait unless something says so, but for auto traits.
    if im.neg && !g.is_auto(x.tr) || im.part {
        x.next = 0;
        return;
    }
    if im.neg {
        whole(g, x.args, x.np, im.ty_tok, &format!("!{}", g.name(g.traits[x.tr as usize].name)));
    }
    if x.tr == DROP {
        drop_impl(g, x.args, im.id, x.np, im);
    }
    if x.tr <= CLONE {
        hand_impl(g, x.tr, x.args, im);
    }
    if g.traits[x.tr as usize].lang == La::LEGACY as u8 + 1 {
        if let Some(d) = adt_no(g, x.args) {
            g.adts.at(d as usize).repr |= attr::RECV;
        }
    }
    if g.traits[x.tr as usize].lang == La::COERCE as u8 + 1 {
        if let Some(d) = adt_no(g, g.trargs(x.tr, &x.args)[0]) {
            g.adts.at(d as usize).repr |= attr::COERCE;
        }
    }
    g.list_impl(x.tr, x.next, im.id);
}

/// Fails if an impl of `tr` is for `ty` but not for all types of its kind. It may have more parameters, which its
/// bounds settle: `T: Trait<Assoc = U>`.
fn whole(g: &G, ty: Ty, np: u32, tk: u32, tr: &str) {
    if let (0, Tk::App(_, s, n)) = (mods(ty), g.tys[(ty & BASE) as usize]) {
        let l = g.tylist.slice(s as usize, n as usize);
        if n > np
            || l.iter()
                .enumerate()
                .any(|(i, t)| t.wrapping_sub(t::PARAM0) >= t::NPARAM || l[..i].contains(t))
        {
            fail(tk, format!("`{tr}` impls cannot be specialized"));
        }
    }
}

/// Notes in the definition of `ty` that impl `id` is its `Drop`. That must be for all types of the kind.
fn drop_impl(g: &'static G, ty: Ty, id: u32, np: u32, im: &Impl) {
    let a = match if mods(ty) == 0 { g.tys[ty as usize] } else { Tk::Prim } {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => a,
        _ => fail(im.ty_tok, "the `Drop` trait may only be implemented for local structs and enums"),
    };
    let x = g.adts.at(a as usize);
    whole(g, ty, np, im.ty_tok, "Drop");
    if x.derive >> COPY & 1 != 0 {
        fail(attr::name_at(g, x), "the trait `Copy` cannot be implemented for a type with a destructor");
    }
    x.drop = id + 1;
    *g.dr.get_mut() = true;
    *g.mayd.get_mut() = true;
    if g.core.0 == *g.root {
        g.noisy.lock().unwrap().push(a);
    }
}

/// Notes in the definition of `ty` that impl `im` is that of `tr`, `Copy` or `Clone`.
fn hand_impl(g: &'static G, tr: u32, ty: Ty, im: &Impl) {
    // Core has impls for what is `Copy` by itself; they say the same.
    if g.in_core(im.module)
        && (mods(ty) != 0 || !matches!(g.tys[ty as usize], Tk::Struct(_) | Tk::Enum(_) | Tk::App(..)))
    {
        return;
    }
    let name = g.name(g.traits[tr as usize].name);
    let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..), 0) = (g.tys[(ty & BASE) as usize], mods(ty)) else {
        fail(im.ty_tok, format!("the trait `{name}` may only be implemented for structs and enums"))
    };
    let a = g.adts.at(a as usize);
    if a.derive >> tr & 1 != 0 && !g.odd_arg(ty) {
        fail(
            im.ty_tok,
            format!("conflicting implementations of trait `{name}` for type `{}`: it is derived too", g.tyname(ty)),
        );
    }
    a.derive |= 1 << (HAND + tr);
    *g.hc.get_mut() = true;
}

/// Impls of `CoerceUnsized` and `DispatchFromDyn` say that a struct can become another of its kind: one of its fields
/// does, which must be able to.
pub fn coercions(g: &'static G, fx: &mut fx::Fx) {
    for i in g.base.timpls as usize..g.timpls.len() {
        let im = &g.timpls[i];
        let l = g.traits[im.tr as usize].lang;
        let disp = l == La::DISPATCH as u8 + 1;
        if !disp && l != La::COERCE as u8 + 1 || im.neg {
            continue;
        }
        let name = if disp { "DispatchFromDyn" } else { "CoerceUnsized" };
        let (from, to) = g.pair(im.args);
        if mods(from) != 0 && g.core.0 == *g.root {
            continue;
        } // those of pointers are in core
        let of = |t: Ty| adt_no(g, t).filter(|a| g.adts[*a as usize].kind != 3);
        let a = match (of(from), of(to)) {
            (Some(a), Some(b)) if a == b => &g.adts[a as usize],
            _ => fail(im.tok, format!("the trait `{name}` may only be implemented for a coercion between structures")),
        };
        if disp && a.repr & (attr::C | attr::PACKED) != 0 {
            fail(im.tok, "structs implementing `DispatchFromDyn` may not have `#[repr(packed)]` or `#[repr(C)]`");
        }
        let args = |t: Ty| match g.tys[t as usize] {
            Tk::App(_, s, n) => g.tylist.slice(s as usize, n as usize),
            _ => &[],
        };
        let mut new = vec![];
        for f in g.fields.slice(a.fields as usize, a.nfields as usize) {
            let (x, y) = (fx.nz(g.subst(f.ty, args(from))), fx.nz(g.subst(f.ty, args(to))));
            if adt_no(g, x) == Some(g.lang[La::PHANTOM as usize]) {
                continue;
            }
            if x != y {
                new.push((x, y));
            } else if disp && (x & LOCAL != 0 || g.layout(x).size != 0 || g.layout(x).lg != 0) {
                fail(
                    im.tok,
                    format!(
                        "the trait `DispatchFromDyn` does not allow a field like `{}`, of type `{}`, besides the \
                        one being coerced: only one without size, alignment or type parameters",
                        g.name(f.name),
                        g.tyname(x)
                    ),
                );
            }
        }
        let [(x, y)] = new[..] else {
            fail(
                im.tok,
                format!(
                    "implementing `{name}` requires {} field to be coerced",
                    if new.is_empty() { "a" } else { "only one" }
                ),
            )
        };
        fx.enter_wf(im.b0, im.nb, None, im.tok - 1);
        fx.demand(im.tr, g.intern_tuple(&[x, y]), im.tok);
    }
}

/// Reads the associated types of impl `id`, once all impls are entered.
pub fn impl_types(g: &'static G, fx: &mut fx::Fx, im: &Impl, id: usize) {
    if !g.items(im).iter().any(|x| dk(x.1) == d::ATYPE) {
        return;
    }
    let ti = g.timpls[id];
    fx.reset();
    (fx.module, fx.self_ty) = (im.module, g.trargs(ti.tr, &ti.args)[0]);
    if im.gt != 0 {
        fx.generics(im.gt, 0, false);
    }
    fx.enter_impl(im, ti.tr, ti.args);
    for &(n, x, _) in g.items(im) {
        if dk(x) != d::ATYPE {
            continue;
        }
        fx.p = di(x) as u32;
        let it = di(g.names.get(TROWN | ti.tr, n).ty) as u32;
        fx.same_lifetimes(it);
        let plain = g.tok(fx.p) == lex::k::EQ && g.atys[it as usize].np == 0;
        if plain {
            fx.p += 1;
        } else {
            fx.gat_value(im, id as u32, it);
        }
        (fx.impls, fx.al) = (
            if fx.has_feat(mac::ITIAT) || inside() {
                fx::opaque::RET | fx::opaque::ALI
            } else {
                0
            },
            fx::opaque::ALIAS + 1 + id as u32,
        );
        let ty = fx.ty_unsized();
        fx.impls = 0;
        g.check_area(ti.tr, ti.args, ty, fx.p - 1);
        if ty & LOCAL == 0
            && g.lacking(ty)
            && !g.atys[it as usize].rlx
            && !fx.granted(g.lang[glob::La::TSIZED as usize], ty)
        {
            fail(fx.p - 1, format!("the size of `{}` is not known, as an associated type must be", g.tyname(ty)));
        }
        let own = if plain {
            None
        } else {
            g.wheres
                .lock()
                .unwrap()
                .last()
                .filter(|w| (w.0, w.1) == (id as u32, it) && w.3 != 0)
                .map(|w| (w.3, w.2.clone()))
        };
        if ti.rlx != 0 && ti.rlx != !0 || own.is_some() {
            let (r, l) = own.unwrap_or_default();
            fx.open_value(&ti, it, ty, r, &l);
        }
        if plain && g.tok(fx.p) == lex::kw(lex::s::WHERE) {
            fx.p = di(x) as u32;
            fx.gat_value(im, id as u32, it);
            fx.ty_unsized();
        } else if g.tok(fx.p) != lex::k::SEMI && plain {
            fail(fx.p, "expected `;`");
        }
        if g.atys[it as usize].np != 0 {
            fx.generics(im.gt, 0, false);
            fx.gat = 0;
        }
        g.iitems
            .set((ti.items + g.iitem(g.names.get(TROWN | ti.tr, n).ty, ti.tr)) as usize, ty + 1);
    }
}

/// Does the impl have a parameter with `#[may_dangle]`?
#[cold]
fn dangle(g: &G, im: &Impl) -> bool {
    let Some(s) = g.syms.find("may_dangle") else {
        return false;
    };
    let (mut p, mut n) = (im.gt & !GC, 0);
    // Only lifetimes.
    if p == 0 {
        p = im.ty_tok;
        while p > 0 && g.tok(p) != lex::kw(lex::s::IMPL) {
            p -= 1;
        }
        p += 1;
    }
    loop {
        let t = g.tok(p);
        if t == lex::k::LT {
            n += 1;
        } else if t == lex::k::GT {
            n -= 1;
        } else if t == lex::tok(lex::k::IDENT, s) {
            return true;
        }
        if n <= 0 || t == lex::k::EOF {
            return false;
        }
        p += 1;
    }
}

/// Has the type or trait `n`, declared around `at` in a library, `#[rustc_has_incoherent_inherent_impls]`?
#[cold]
fn open_to(g: &G, n: u32, at: u32) -> bool {
    use lex::k;
    let Some(s) = g.syms.find("rustc_has_incoherent_inherent_impls") else {
        return false;
    };
    if at >= load::X0 {
        return false;
    }
    let from = g.crate_at(at).tok;
    (from..at).rev().filter(|&q| g.tok(q) == lex::tok(k::IDENT, s)).any(|q| {
        let mut p = q + 2;
        while p < at && g.tok(p) == k::HASH {
            p += 2 + (g.tok(p + 1) >> 6);
        }
        (p..p + 8).any(|p| g.tok(p) == lex::tok(k::IDENT, n))
    })
}

/// Has each item of an inherent impl `#[rustc_allow_incoherent_impl]`?
#[cold]
fn allowed(g: &G, im: &Impl) -> bool {
    use lex::k;
    let Some(s) = g.syms.find("rustc_allow_incoherent_impl") else {
        return false;
    };
    let mut p = im.ty_tok;
    while g.tok(p) & 63 != k::LC {
        if g.tok(p) == k::EOF {
            return false;
        }
        p += if matches!(g.tok(p) & 63, k::LP | k::LB) {
            (g.tok(p) >> 6) + 1
        } else {
            1
        };
    }
    let end = p + (g.tok(p) >> 6);
    p += 1;
    while p < end {
        let mut has = false;
        while g.tok(p) == k::HASH {
            has |= g.tok(p + 2) == lex::tok(k::IDENT, s);
            p += 2 + (g.tok(p + 1) >> 6);
        }
        let mut c = false;
        while p < end {
            c |= g.tok(p) == lex::kw(lex::s::CONST) && g.tok(p + 1) & 63 == k::IDENT;
            let t = g.tok(p) & 63;
            p += if matches!(t, k::LP | k::LB | k::LC) {
                (g.tok(p) >> 6) + 1
            } else {
                1
            };
            if t == k::SEMI || t == k::LC && !c {
                break;
            }
        }
        if !has {
            return false;
        }
    }
    true
}

/// Resolves the header of an inherent impl and enters its items. Those whose name is taken go to `clash`: owner, name,
/// item.
pub fn inherent_impl(g: &'static G, fx: &mut fx::Fx, im: &Impl, clash: &mut Vec<(Ty, u32, Def)>) {
    fx.reset();
    (fx.p, fx.module, fx.self_ty) = (im.ty_tok, im.module, NONE);
    (fx.rlx, fx.szd) = (0, 0);
    let np = if im.gt != 0 {
        fx.enter_impl(im, NONE, 0);
        fx.generics(im.gt, 0, false).1
    } else {
        0
    };
    let mut own = g.core.0 == *g.root || g.feat(mac::RUSTC) && allowed(g, im);
    let ty = if own || g.feat(mac::EXTTY) || g.edition(fx.p) < "2021" || {
        let mut q = fx.p;
        while g.tok(q) & 63 == lex::k::NTO {
            q += 1;
        }
        g.tok(q) == lex::kw(lex::s::DYN) || g.tok(q) & 63 == lex::k::LP
    } {
        fx.ty_unsized()
    } else {
        fx.ty()
    };
    let object = mods(ty) == 0 && matches!(g.tys[ty as usize], Tk::Dyn(..));
    if own && g.core.0 != *g.root && mods(ty) == 0 {
        if let Some((n, q)) = match g.tys[ty as usize] {
            Tk::Dyn(d, _, _) => (g.shape(d).0 != NONE).then(|| {
                let t = &g.traits[g.shape(d).0 as usize];
                (t.name, t.tok)
            }),
            _ => g.adt(ty).map(|a| (a.name, a.tok)),
        } {
            own = open_to(g, n, q);
        }
    }
    if object && matches!(g.tys[ty as usize], Tk::Dyn(d, _, _) if g.shape(d).0 == NONE) {
        fail(im.ty_tok, "cannot define inherent `impl` for a dyn auto trait");
    }
    if let Tk::Dyn(d, _, _) = g.tys[(ty & glob::BASE) as usize] {
        if object && !own && g.shape(d).0 != NONE && g.shape(d).0 < g.base.traits {
            fail(
                im.ty_tok,
                format!(
                    "cannot define inherent `impl` for a type outside of the crate where the type is defined: `{}`",
                    g.tyname(ty)
                ),
            );
        }
    }
    if g.tok(fx.p) & 63 != lex::k::LC && g.tok(fx.p) != lex::kw(lex::s::WHERE) {
        fail(fx.p, "expected `{`");
    }
    let mut l = vec![];
    fx.self_ty = ty;
    if im.gt != 0 {
        fx.impl_bounds(im.gt, &mut l);
    } else {
        fx.where_bounds(&mut vec![]);
    }
    if fx.deferred {
        return;
    }
    let (b0, nb) = if l.is_empty() {
        (0, 0)
    } else {
        (g.bounds.extend(&l), l.len() as u16)
    };
    if mods(ty) != 0 && !(own && g.deref(ty).0 > MUTREF)
        || mods(ty) == 0
            && !matches!(g.tys[ty as usize], Tk::Struct(_) | Tk::Enum(_) | Tk::App(..))
            && !(own
                && matches!(
                    g.tys[ty as usize],
                    Tk::Prim | Tk::Slice(_) | Tk::Array(..) | Tk::Tuple(..) | Tk::FnPtr(..)
                ))
            && !object
    {
        fail(im.ty_tok, "impl target must be a struct or enum");
    }
    if !own && g.adt(ty).is_some_and(|a| a.ty < g.base.tys) {
        fail(
            im.ty_tok,
            format!(
                "cannot define inherent `impl` for a type outside of the crate where the type is defined: `{}`",
                g.tyname(ty)
            ),
        );
    }
    if np != 0 && !g.settled(ty, np, &l) {
        fail(im.gt & !GC, "an impl's type parameter must appear in its type");
    }
    fx.rlx &= !fx.szd;
    if fx.rlx != 0 {
        fx.sized_args(ty, &l, im.ty_tok, false);
    }
    let owner = g.owner(ty);
    if np == 0 && g.hasj(ty) {
        g.selfj.lock().unwrap().extend(g.items(im).iter().map(|x| x.1));
    }
    for &(n, x, vis) in g.items(im) {
        if dk(x) == d::FN {
            let f = g.fns.at(di(x));
            f.vis = vis;
            f.self_ty = ty;
            f.igt = im.gt;
            (f.b0, f.nb, f.nib) = (b0, nb, nb);
        } else if dk(x) == d::CONST {
            let c = g.consts.at(di(x));
            (c.self_ty, c.igt, c.np, c.b0, c.nb, c.vis) = (ty, im.gt, np, b0, nb as u32, vis);
            g.mark(n, 1);
        } else {
            fail(di(x) as u32, "associated types are only allowed in impls of traits");
        }
        let y = if dk(x) == d::FN && g.in_traits(n) {
            mkdef(d::CANDS, g.cands.extend(&[Cand { def: x, next: 0 }]))
        } else {
            x
        };
        if (own || object) && g.adt(ty).is_none() {
            g.mark(n, 2);
        }
        if !g.names.at(TYOWN | owner, n).define(1, y, 0) {
            clash.push((owner, n, x));
        }
    }
}
