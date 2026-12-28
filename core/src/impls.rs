//! The headers of impls: `trait_impl` and `inherent_impl` read one, `link_impl` lets others find it.
use crate::lex::Token;
use crate::{
    attr, collect,
    decls::has_init,
    fx,
    fx::Fx,
    glob::{self, *},
    inside, lex, lint, load, mac,
    overlaps::twice_at,
};

/// The struct or enum that type `t` is, not a pointer to one.
pub fn adt_no(g: &G, t: Ty) -> Option<AdtId> {
    match g.kind(t) {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) if mods(t) == 0 => Some(a),
        _ => None,
    }
}

/// An impl of a trait of another crate must be for a type of this one: some type in the trait reference, with no type
/// parameter before it that is not within another type.
fn orphan(g: &G, tr: TraitId, args: Ty, im: &Impl) {
    let (tk, neg) = (im.ty_tok, im.neg);
    // What the compiler implements itself is dealt with where that is known.
    if tr >= g.base.traits {
        return;
    }
    let l = g.trargs(tr, &args);
    let adt = |t: Ty| match g.kind(t) {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => Some(a),
        _ => None,
    };
    if tr < NBT && !(neg && !g.in_core(g.root.peek())) && !adt(l[0]).is_some_and(|a| a < g.base.adts) {
        return;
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
    // `&T` and `Box<T>` are as local as `T`.
    let inner = |mut t: Ty| loop {
        t = if mods(t) != 0 {
            let (k, i) = g.deref(t);
            if k > MUTREF {
                return t;
            }
            i
        } else {
            match g.tys[t] {
                Tk::App(a, l) if g.funda(a) && a < g.base.adts => g.list(l)[0],
                _ => return t,
            }
        };
    };
    let is_local = |t: Ty| {
        mods(t) == 0
            && match g.tys[t] {
                Tk::Dyn(d, _, _) => g.shape(d).0.is_some_and(|tr| tr >= g.base.traits),
                _ => adt(t).is_some_and(|a| a >= g.base.adts),
            }
    };
    let covered = |i: u32, local: Ty| {
        format!(
            "type parameter `{}` must be covered by another type when it appears before the first local type (`{}`)",
            g.tyname(Ty::param(i)),
            crate::wording::replace_params(&g.tyname(local), |_| "_".into())
        )
    };
    // The parameters in a projection before the first local type. What that is may be the parameter itself, but rustc
    // has not always looked at them, so it only warns.
    let mut projected = vec![];
    for (n, t) in l.iter().map(|t| inner(*t)).enumerate() {
        if is_local(t) {
            if n == 0 && g.is_auto(tr) && (mods(l[0]) != 0 || adt(l[0]).is_none()) {
                fail(
                    tk,
                    format!(
                        "cross-crate traits with a default impl, like `{
                        }`, can only be implemented for a struct/enum type, \
                            not `{}`",
                        g.name(g.traits[tr].name),
                        g.tyname(l[0])
                    ),
                );
            }
            projected.sort_unstable();
            projected.dedup();
            for i in projected {
                g.lint
                    .note(g, param_at(g, im.gt, i), lint::l::uncovered_param_in_projection, covered(i, t));
            }
            return;
        }
        if mods(t) != 0 {
            continue;
        }
        let i = match g.tys[t] {
            Tk::Proj(it, _) if g.hasp(t) => {
                let mut l = vec![];
                g.params_in(t, &mut l);
                l.retain(|i| !consts(*i));
                match l.first() {
                    Some(i) if g.opaque(it) => *i,
                    _ if projected.is_empty() => {
                        projected = l;
                        continue;
                    }
                    _ => continue,
                }
            }
            Tk::Param(i) if !consts(i) => {
                if !is_projection(g, im, n) {
                    i
                } else {
                    if projected.is_empty() {
                        projected.push(i);
                    }
                    continue;
                }
            }
            _ => continue,
        };
        let msg = match l[n + 1..].iter().map(|t| inner(*t)).find(|t| is_local(*t)) {
            Some(local) => covered(i, local),
            None => format!(
                "type parameter `{0}` must be used as an argument to some local type (e.g., `MyStruct<{0}>`)",
                g.tyname(Ty::param(i))
            ),
        };
        fail(param_at(g, im.gt, i), msg);
    }
    let of = match g.kind(l[0]) {
        Tk::Struct(_) | Tk::Enum(_) | Tk::App(..) if mods(l[0]) == 0 => "types defined outside of the crate",
        Tk::Prim if mods(l[0]) == 0 && l[0] != t::UNIT && l[0] != t::NEVER => "primitive types",
        _ => "arbitrary types",
    };
    CompileError::new(tk, format!("only traits defined in the current crate can be implemented for {of}"))
        .with_code(117)
        .raise();
}

/// Is input `n` of the trait reference of `im`, of which 0 is the type that it is for, written as an associated type,
/// `<T as Trait>::Item` or `T::Item`, or as a reference to one?
#[cold]
fn is_projection(g: &G, im: &Impl, n: usize) -> bool {
    use lex::{k, kw, s};
    let mut q = im.for_tok + 1;
    if let Some(mut commas) = n.checked_sub(1) {
        let end = im.for_tok - 1;
        if !matches!(g.tok(end), k::GT | k::SHR) {
            return false;
        }
        q = crate::spans::open_angle(g, end);
        // `Trait<<T as Other>::Item>`
        let mut depth = (g.tok(q) == k::SHL) as i32;
        if depth == 1 && commas == 0 {
            return true;
        }
        q += 1;
        while q < end && (commas != 0 || g.tok(q).kind() == k::LIFE) {
            match g.tok(q) {
                k::LT => depth += 1,
                k::SHL => depth += 2,
                k::GT => depth -= 1,
                k::SHR => depth -= 2,
                k::COMMA if depth == 0 => commas -= 1,
                t if mac::opens(t) => q += t.payload(),
                // A lifetime is not among the types.
                t if t.kind() == k::LIFE && depth == 0 && g.tok(q + 1) == k::COMMA => q += 1,
                _ => {}
            }
            q += 1;
        }
    }
    while matches!(g.tok(q).kind(), k::AND | k::ANDAND | k::LIFE | k::LP) || g.tok(q) == kw(s::MUT) {
        q += 1;
    }
    let t = g.tok(q);
    let is_type = || {
        let mut is = t == kw(s::SELFTY);
        g.generics(im.gt, |sym, _| is |= t == lex::tok(k::IDENT, sym));
        is
    };
    t == k::LT || g.tok(q + 1) == k::PATH && is_type()
}

/// Reads the header of trait impl `im`, checks what can be told without knowing the other impls, and matches its items
/// with those of the trait. The result is in `G::timpls`; `link_impl` lets others find it.
pub fn trait_impl(g: &G, fx: &mut Fx, im: &Impl) {
    use lex::{k, kw, s};
    fx.reset();
    // First the type, as `Self` may be in the arguments of the trait, which stand in front of it.
    (fx.p, fx.module, fx.self_ty) = (im.for_tok + 1, im.module, Ty::NONE);
    let np = if im.gt != 0 { fx.generics(im.gt, 0, false).1 } else { 0 };
    fx.enter_impl(im, None, t::UNIT);
    let ty = fx.ty_unsized();
    fx.self_ty = ty;
    let behind = fx.p;
    if g.tok(behind).kind() != k::LC && g.tok(behind) != kw(s::WHERE) {
        fail(behind, "expected `{`");
    }
    fx.p = im.ty_tok;
    let (tr, args) = fx.trait_of_ref(ty);
    if fx.constrained() {
        fail(im.ty_tok, "associated item constraints are not allowed here");
    }
    only_by_compiler(g, im, tr);
    if fx.p != im.for_tok {
        fail(fx.p, "expected `for`");
    }
    if !fx.deferred && !g.hasj(args) {
        orphan(g, tr, args, im);
    }
    fx.enter_impl(im, Some(tr), args);
    fx.p = behind;
    let mut bounds = vec![];
    (fx.rlx, fx.szd) = (0, 0);
    fx.impl_bounds(im.gt, &mut bounds);
    if fx.deferred {
        return;
    }
    if let Some(i) = g.unsettled(args, np, &bounds) {
        unconstrained(g, im.gt, i);
    }
    let t = g.traits[tr];
    qualifiers(g, im, tr, &t);
    if im.part {
        if g.is_auto(tr) {
            fail(im.ty_tok, "impls of auto traits cannot be default");
        }
        // In it the type has the trait, whoever implements it.
        bounds.push(Bound { tr: tr.into(), args });
    }

    let (b0, nb) = (g.bounds.extend(&bounds), bounds.len() as u32);
    let own = Header { im, tr, ty, np, b0, nb };
    let mut items = match_items(g, &own, &t);
    if im.neg {
        items.fill(Def::NONE);
    }
    // In a crate with specialization `inherit` asks what is missing.
    let special = g.feat(Feature::MinSpecialization);
    if !im.neg && !special {
        g.alone(|| nothing_missing(g, im, tr, &t, &items));
    }
    if !im.neg && !im.part && tr < g.base.traits && g.staged.peek() > g.old.modules {
        if let Some(l) = collect::one_of(g, tr) {
            if !(0..t.nf).any(|i| items[i as usize].is_some() && l.contains(&g.fns[t.f0.nth(i)].name)) {
                let names: Vec<_> = l.iter().map(|n| format!("`{}`", g.name(*n))).collect();
                fail(im.ty_tok, format!("not all trait items implemented, missing one of: {}", names.join(", ")));
            }
        }
    }
    let marks = if im.neg { None } else { default_marks(g, &items) };
    let types = t.nf + t.nc;
    // `impl_types` reads those associated types that are given; the others are the default.
    let given = items.iter().zip(0..).map(|(x, i)| match i {
        i if i < types => (*x).into(),
        i if x.is_none() && !special && !im.neg => g.default_type(t.t0.nth(i - types), args, np),
        _ => ImplItem::NONE,
    });
    let items: Vec<ImplItem> = given.chain(marks.iter().flatten().copied()).collect();

    fx.rlx &= !fx.szd;
    fx.sized_bounds(&bounds, 0, im.ty_tok);
    if fx.rlx != 0 {
        let l = g.trargs(tr, &args);
        for t in l {
            fx.sized_args(*t, &bounds, im.ty_tok, false);
        }
        if !inside() {
            fx.open_head(tr, l, &bounds, im.ty_tok);
        }
    }
    let head = HEAD | g.head(g.trargs(tr, &args)[0]);
    g.timpls.set(
        im.id,
        TImpl {
            shown: false,
            tr: tr,
            args,
            np,
            b0,
            nb,
            items: g.iitems.extend(&items),
            head,
            tok: im.ty_tok,
            neg: im.neg,
            part: im.part,
            konst: im.konst || g.in_core(im.module) && !inside(),
            rlx: fx.rlx,
            dfl: marks.is_some(),
            par: Maybe::NONE,
        },
    );
}

/// What the items of an impl take over from its header.
struct Header<'a> {
    im: &'a Impl,
    tr: TraitId,
    ty: Ty,
    np: u32,
    b0: BoundId,
    nb: u32,
}

/// Fails if only the compiler implements trait `tr`, or if doing so is not stable.
fn only_by_compiler(g: &G, im: &Impl, tr: TraitId) {
    let t = &g.traits[tr];
    let refuse = |name: &str| fail(im.ty_tok, format!("explicit impls for the `{name}` trait are not permitted"));
    if t.is_alias() {
        fail(im.ty_tok, format!("expected trait, found trait alias `{}`", g.name(t.name)));
    }
    if t.is(La::TSIZED) {
        refuse("Sized");
    }
    if t.is(La::UNSIZE) {
        refuse("Unsize");
    }
    if t.is(La::TRANSMUTE) {
        refuse("TransmuteFrom");
    }
    if g.fn_ptr_trait(tr) {
        refuse("FnPtr");
    }
    if g.innate(tr).is_some() {
        refuse(&g.name(t.name));
    }
    // `FnOnce`, `FnMut` and `Fn`.
    if tr > CLONE && tr < DROP && !g.in_core(im.module) && g.own(im.ty_tok) {
        if !g.feat(Feature::UnboxedClosures) {
            fail(im.ty_tok, format!("manual implementations of `{}` are experimental", g.name(t.name)));
        }
        g.needs(im.ty_tok, Feature::FnTraits);
    }
}

/// Do `unsafe`, `!` and `const` of impl `im` go with its trait, and may it be here?
fn qualifiers(g: &G, im: &Impl, tr: TraitId, t: &Trait) {
    let name = || g.name(t.name);
    if im.uns && im.neg {
        fail(im.ty_tok, "negative impls cannot be unsafe");
    }
    if (im.uns || im.neg) && name() == "Freeze" && g.in_core(t.module) {
        g.gate(im.ty_tok, "freeze_impls");
    }
    // `Drop` is safe, but `unsafe impl<#[may_dangle] T> Drop` is not.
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
        let first = g.items(im)[0].1;
        fail(item_at(g, first) + (dk(first) == d::CONST) as u32, "negative impls cannot have any items");
    }
    if t.may_overlap() && im.n != 0 {
        fail(im.ty_tok, "impls for marker traits cannot contain items");
    }
    if im.neg && tr == DROP {
        fail(im.ty_tok, "negative `Drop` impls are not supported");
    }
    if im.konst && !t.konst {
        fail(im.ty_tok, format!("const `impl` for trait `{}` which is not `const`", name()));
    }
    let own = t.tok != 0 && g.own(t.tok);
    if own && g.feat(Feature::ImplRestriction) && !collect::may_impl(g, t, im.module) {
        fail(im.ty_tok, format!("trait `{}` cannot be implemented here: its `impl` restriction says where", name()));
    }
}

/// The types `A` of each `<A as Trait>::Item` in the value from `at` to the cursor have to be as public as the value:
/// of that itself nothing shows them any more.
#[cold]
fn check_projected(g: &G, fx: &mut Fx, ti: &TImpl, at: u32) {
    let end = fx.p;
    for q in at..end {
        let opens = matches!(g.tok(q), lex::k::LT | lex::k::SHL) && g.tok(q + 1).kind() != lex::k::LIFE;
        if !opens || !guard(|| g.skip_ty(q + 1)).is_ok_and(|to| to < end && g.tok(to) == lex::kw(lex::s::AS)) {
            continue;
        }
        fx.p = q + 1;
        let ty = fx.ty_unsized();
        g.check_area(ti.tr, ti.args, ty, end - 1);
    }
    fx.p = end;
}

/// Where item `x` of an impl is, for messages: its name, or the end of its generics. Of a type only as long as `x` has
/// a token, until `impl_types`.
fn item_at(g: &G, x: Def) -> u32 {
    match dk(x) {
        d::FN => g.fns[FnId::of(x)].sig - 1,
        d::CONST => g.consts[ConstId::of(x)].tok - 1,
        _ => g.type_at[di(x)] - 1,
    }
}

/// Puts the items of an impl in the order of the trait: fns, constants, types; `NONE` where there is none. They learn
/// here what they belong to.
fn match_items(g: &G, own: &Header, t: &Trait) -> Vec<Def> {
    let &Header { im, tr, ty, np, b0, nb } = own;
    let mut items = vec![Def::NONE; (t.nf + t.nc + t.nt) as usize];
    for &(name, x, _) in g.items(im) {
        g.alone(|| {
            let e = g.names.get(Owner::of_trait(tr), name);
            let of_trait = if dk(x) == d::ATYPE { e.ty } else { e.val };
            let at = || item_at(g, x);
            if of_trait.is_none() || dk(of_trait) != dk(x) {
                let kind = match dk(x) {
                    d::FN => "method",
                    d::CONST => "const",
                    _ => "type",
                };
                fail(at(), format!("{kind} `{}` is not a member of trait `{}`", g.name(name), g.name(t.name)));
            }
            let new = match dk(of_trait) {
                d::CONST => true,
                d::FN => g.fns[FnId::of(of_trait)].inl & collect::NEWFN != 0,
                _ => false,
            };
            if new && collect::older(g, of_trait) {
                collect::stable(g, of_trait, at());
            }
            match dk(x) {
                d::FN => {
                    let declared = &g.fns[FnId::of(of_trait)];
                    if g.feat(Feature::FinalAssociatedFunctions) && collect::is_final(g, declared) {
                        let name = g.name(name);
                        fail(
                            at(),
                            format!(
                                "cannot override `{name}` because it already has a `final` definition in the trait"
                            ),
                        );
                    }
                    let track = declared.track;
                    let f = g.fns.at(FnId::of(x));
                    f.track |= track;
                    (f.self_ty, f.igt, f.b0, f.nb, f.home) = (ty, im.gt, b0, nb as u16, Home::Impl(im.id).into());
                }
                d::CONST => {
                    let c = g.consts.at(ConstId::of(x));
                    (c.self_ty, c.igt, c.b0, c.nb, c.home, c.np) = (ty, im.gt, b0, nb, Home::Impl(im.id).into(), np);
                }
                _ => {}
            }
            let slot = &mut items[g.iitem(of_trait, tr) as usize];
            if slot.is_some() {
                let second = if dk(x) == d::ATYPE {
                    twice_at(g, im.ty_tok, name)
                } else {
                    at()
                };
                let twice = format!("duplicate definitions with name `{}`", g.name(name));
                fail(second, if of_trait.is_some() { twice + ":" } else { twice });
            }
            *slot = x;
        });
    }
    items
}

/// Fails if an item of trait `t` has no default and is not in `items` either.
fn nothing_missing(g: &G, im: &Impl, tr: TraitId, t: &Trait, items: &[Def]) {
    let mut missing = vec![];
    // Not what is `where Self: Sized`, perhaps: see `Fx::check_impl`.
    let may_lack = |mut q: u32| {
        while !matches!(g.tok(q).kind(), lex::k::SEMI | lex::k::LC | lex::k::EOF) {
            if g.tok(q) == lex::tok(lex::k::IDENT, lex::s::SIZED) {
                return true;
            }
            q += 1;
        }
        false
    };
    let (fns, others) = items.split_at(t.nf as usize);
    let (consts, types) = others.split_at(t.nc as usize);
    if tr == DROP && fns.iter().all(|x| x.is_none()) {
        fail(im.ty_tok, "not all trait items implemented, missing: `drop`");
    }
    for i in (0..t.nc).filter(|i| consts[*i as usize].is_none()) {
        let c = &g.consts[t.c0.nth(i)];
        if !has_init(g, c.tok) || collect::bodiless(g, t.c0.nth(i).def(), im.ty_tok) {
            missing.push((c.tok, c.name));
        }
    }
    for i in (0..t.nt).filter(|i| types[*i as usize].is_none()) {
        let a = &g.atys[t.t0.nth(i)];
        if a.name != lex::s::IMPL && a.hid.get().is_none() && !may_lack(a.tok) {
            missing.push((a.tok, a.name));
        }
    }
    for i in (0..t.nf).filter(|i| fns[*i as usize].is_none()) {
        let f = &g.fns[t.f0.nth(i)];
        let lacks = if !f.has_body() {
            !may_lack(f.sig)
        } else {
            g.staged.peek() > g.old.modules && collect::bodiless(g, t.f0.nth(i).def(), im.ty_tok)
        };
        if lacks {
            missing.push((f.sig, f.name));
        }
    }
    if !missing.is_empty() {
        // As they follow each other in the trait.
        missing.sort();
        let names: Vec<String> = missing.iter().map(|x| format!("`{}`", g.name(x.1))).collect();
        let msg = format!("not all trait items implemented, missing: {}", names.join(", "));
        let mut e = CompileError::new(im.ty_tok, msg).marking(crate::marks::Extent::Head);
        if missing.len() < 4 && g.mine(t.tok) {
            for (tok, name) in &missing {
                // From its keyword on, with the `;` only of a fn.
                let head = crate::attr::head_of(g, tok - 1);
                let is_fn = g.tok(*tok).kind() == lex::k::LP || g.tok(*tok) == lex::k::LT;
                let end = (*tok..)
                    .find(|q| matches!(g.tok(*q).kind(), lex::k::SEMI | lex::k::EOF))
                    .unwrap_or(*tok);
                let extent = crate::marks::Extent::UpTo(end + is_fn as u32);
                e = e.beside(head, extent, format!("`{}` from trait", g.name(*name)));
            }
        }
        e.raise();
    }
}

/// For each item whether it is marked `default`; nothing if none is. This follows the items in `G::iitems`.
fn default_marks(g: &G, items: &[Def]) -> Option<Vec<ImplItem>> {
    let marked = g.dflts.lock().unwrap();
    if marked.is_empty() {
        return None;
    }
    let is = |x: Def| x.is_some() && marked.contains(&(item_at(g, x) + 1));
    let marks: Vec<_> = items
        .iter()
        .map(|x| if is(*x) { ImplItem::DEFAULT } else { ImplItem::NONE })
        .collect();
    marks.contains(&ImplItem::DEFAULT).then_some(marks)
}

/// Is trait impl `im` for an associated type? What that is has to be known before anything can find the impl.
pub fn for_proj(g: &G, im: &Impl) -> bool {
    let x = &g.timpls[im.id];
    let t = g.trargs(x.tr, &x.args)[0];
    mods(t) == 0 && matches!(g.itself(t), Some(Tk::Proj(..)))
}

/// `plain_head` for all of them. What is in one may depend on others, as in `impl A<<X as B<Self>>::T> for S`, where
/// `X` is `B<S>` if another impl makes `S` an `A<Y>`.
pub fn plain_heads(g: &G, fx: &mut Fx, impls: &[Impl]) {
    let mut todo: Vec<(&Impl, Ty)> = impls
        .iter()
        .filter(|im| im.for_tok != 0)
        .map(|im| (im, g.timpls[im.id].args))
        .filter(|x| g.hasj(x.1))
        .collect();
    let asked = g.sels.len();
    // Until that is known nobody finds such an impl.
    for (im, args) in &todo {
        let x = g.timpls.at(im.id);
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
fn plain_head(g: &G, fx: &mut Fx, im: &Impl, args: Ty) {
    let x = g.timpls.at(im.id);
    fx.reset();
    fx.module = im.module;
    if im.gt != 0 {
        fx.generics(im.gt, 0, false);
    }
    fx.enter_impl(im, None, t::UNIT);
    fx.p = im.for_tok + 1;
    let new = for_proj(g, im);
    if new && x.tr == DROP {
        fail(im.ty_tok, "the `Drop` trait may only be implemented for local structs and enums");
    }
    x.args = fx.nz(args);
    if g.hasj(x.args) && g.hasp(x.args) {
        // One of a type with parameters, as far as the bounds of the impl tell.
        let t = fx.head_as_bound(x);
        if !t.is_local() {
            x.args = t;
        }
    }
    orphan(g, x.tr, x.args, im);
    let ty = g.trargs(x.tr, &x.args)[0];
    for &(_, i, _) in g.items(im) {
        match dk(i) {
            d::FN => g.fns.at(FnId::of(i)).self_ty = ty,
            d::CONST => g.consts.at(ConstId::of(i)).self_ty = ty,
            _ => {}
        }
    }
    if new {
        x.head = HEAD | g.head(ty);
        link_impl(g, im);
    }
}

/// An impl for the opaque type of an alias is one for the type behind it, too: instances know only that. So there is a
/// copy of it for that type, which only this crate sees, and only while it makes code: each crate makes its own, also
/// of the impls of others, as these may not have theirs yet. See `G::sees_impl`.
pub fn reveal_impls(g: &G) {
    let others = g.oimpls.lock().unwrap().clone();
    for i in others.into_iter().chain(g.own_timpls()) {
        let x = g.timpls[i];
        if !g.hasj(x.args) || x.neg || x.part || x.shown {
            continue;
        }
        let old = glob::show(true);
        let a = guard(|| g.subst(x.args, &params(t::params())));
        glob::show(old);
        let a = a.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e)));
        // Others are found as they are.
        let head = |a: &Ty| g.head(g.trargs(x.tr, a)[0]);
        if head(&a) == head(&x.args) {
            continue;
        }
        let id = g.timpls.push(TImpl { args: a, shown: true, ..x });
        g.reveals.store(true, std::sync::atomic::Ordering::Relaxed);
        g.list_impl(x.tr, HEAD | g.head(g.trargs(x.tr, &a)[0]), id);
    }
}

/// Enters trait impl `im` in the list of the trait and the outermost constructor of its `Self`, which `trait_impl` has
/// left in `next`.
pub fn link_impl(g: &G, im: &Impl) {
    let x = &g.timpls[im.id];
    // Nothing implements a trait unless something says so, but for auto traits.
    if im.neg && !g.is_auto(x.tr) || im.part {
        return;
    }
    if im.neg {
        whole(g, x.args, x.np, im.ty_tok, &format!("!{}", g.name(g.traits[x.tr].name)));
    }
    if x.tr == DROP {
        drop_impl(g, x.args, im.id, x.np, im);
    }
    if x.tr <= CLONE {
        hand_impl(g, x.tr, x.args, im);
    }
    if g.traits[x.tr].is(La::LEGACY) {
        if let Some(d) = adt_no(g, x.args) {
            g.adts.at(d).repr |= attr::RECV;
        }
    }
    if g.traits[x.tr].is(La::COERCE) {
        if let Some(d) = adt_no(g, g.trargs(x.tr, &x.args)[0]) {
            g.adts.at(d).repr |= attr::COERCE;
        }
    }
    g.list_impl(x.tr, x.head, im.id);
}

/// Fails if an impl of `tr` is for `ty` but not for all types of its kind. It may have more parameters, which its
/// bounds settle: `T: Trait<Assoc = U>`.
fn whole(g: &G, ty: Ty, np: u32, tk: u32, tr: &str) {
    if let (0, Tk::App(_, s)) = (mods(ty), g.kind(ty)) {
        let l = g.list(s);
        if s.len() > np || l.iter().enumerate().any(|(i, t)| !t.is_param() || l[..i].contains(t)) {
            fail(tk, format!("`{tr}` impls cannot be specialized"));
        }
    }
}

/// Notes in the definition of `ty` that impl `id` is its `Drop`. That must be for all types of the kind.
fn drop_impl(g: &G, ty: Ty, id: TImplId, np: u32, im: &Impl) {
    let a = match g.itself(ty).unwrap_or(Tk::Prim) {
        Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..) => a,
        _ => fail(im.ty_tok, "the `Drop` trait may only be implemented for local structs and enums"),
    };
    let x = g.adts.at(a);
    whole(g, ty, np, im.ty_tok, "Drop");
    if x.derive >> COPY.bits() & 1 != 0 {
        fail(attr::name_at(g, x), "the trait `Copy` cannot be implemented for this type; the type has a destructor");
    }
    x.drop = Some(id).into();
    g.dr.put(true);
    g.mayd.put(true);
    if g.core.peek().0 == g.root.peek() {
        g.noisy.lock().unwrap().push(a);
    }
}

/// Notes in the definition of `ty` that impl `im` is that of `tr`, `Copy` or `Clone`.
fn hand_impl(g: &G, tr: TraitId, ty: Ty, im: &Impl) {
    // Core has impls for what is `Copy` by itself; they say the same.
    if g.in_core(im.module)
        && (mods(ty) != 0 || !matches!(g.itself(ty), Some(Tk::Struct(_) | Tk::Enum(_) | Tk::App(..))))
    {
        return;
    }
    let name = g.name(g.traits[tr].name);
    let (Tk::Struct(a) | Tk::Enum(a) | Tk::App(a, ..), 0) = (g.kind(ty), mods(ty)) else {
        let msg = format!("the trait `{name}` cannot be implemented for this type");
        CompileError::new(im.ty_tok, msg)
            .with_code(206)
            .label("type is not a structure or enumeration")
            .raise()
    };
    let (row, a) = (a, &g.adts[a]);
    if a.derive >> tr.bits() & 1 != 0 && !g.odd_arg(ty) {
        fail(im.ty_tok, format!("conflicting implementations of trait `{name}` for type `{}`", g.tyname(ty)));
    }
    // Mostly it is known of one of another crate, as with `impl Clone for Box<dyn Own>`, which others may be reading.
    let by_hand = 1 << (HAND + tr.bits());
    if a.derive & by_hand == 0 {
        g.adts.at(row).derive |= by_hand;
    }
    g.hc.put(true);
}

/// Impls of `CoerceUnsized` and `DispatchFromDyn` say that a struct can become another of its kind: one of its fields
/// does, which must be able to.
pub fn coercions(g: &G, fx: &mut Fx) {
    for i in g.own_timpls() {
        let im = &g.timpls[i];
        let l = g.traits[im.tr].lang;
        let disp = l.is(La::DISPATCH);
        if !disp && !l.is(La::COERCE) || im.neg {
            continue;
        }
        let name = if disp { "DispatchFromDyn" } else { "CoerceUnsized" };
        let (from, to) = g.pair(im.args);
        if mods(from) != 0 && g.core.peek().0 == g.root.peek() {
            continue;
        } // those of pointers are in core
        let of = |t: Ty| adt_no(g, t).filter(|a| !g.adts[*a].is_enum());
        let a = match (of(from), of(to)) {
            (Some(a), Some(b)) if a == b => &g.adts[a],
            _ => fail(im.tok, format!("the trait `{name}` may only be implemented for a coercion between structures")),
        };
        if disp && a.repr & (attr::C | attr::PACKED) != 0 {
            fail(im.tok, "structs implementing `DispatchFromDyn` may not have `#[repr(packed)]` or `#[repr(C)]`");
        }
        let args = |t: Ty| match g.tys[t] {
            Tk::App(_, s) => g.list(s),
            _ => &[],
        };
        let mut new = vec![];
        for f in g.fields.slice(a.fields, a.nfields as usize) {
            let (x, y) = (fx.nz(g.subst(f.ty, args(from))), fx.nz(g.subst(f.ty, args(to))));
            if adt_no(g, x).is_some_and(|a| g.is_lang(a, La::PHANTOM)) {
                continue;
            }
            if x != y {
                new.push((x, y));
            } else if disp && (x.is_local() || g.layout(x).size != 0 || g.layout(x).lg != 0) {
                fail(
                    im.tok,
                    "the trait `DispatchFromDyn` may only be implemented for structs containing the field being \
                    coerced, ZST fields with 1 byte alignment that don't mention type/const generics, and nothing else",
                );
            }
        }
        let [(x, y)] = new[..] else {
            fail(
                im.tok,
                format!(
                    "implementing `{name}` {} to be coerced",
                    if new.is_empty() {
                        "requires a field"
                    } else {
                        "does not allow multiple fields"
                    }
                ),
            )
        };
        fx.enter_wf(im.b0, im.nb, None, im.tok - 1);
        fx.demand(im.tr.into(), g.intern_tuple(&[x, y]), im.tok);
    }
}

/// Reads the associated types of impl `id`, once all impls are entered.
pub fn impl_types(g: &G, fx: &mut Fx, im: &Impl, id: TImplId) {
    if !g.items(im).iter().any(|x| dk(x.1) == d::ATYPE) {
        return;
    }
    let ti = g.timpls[id];
    fx.reset();
    (fx.module, fx.self_ty) = (im.module, g.trargs(ti.tr, &ti.args)[0]);
    if im.gt != 0 {
        fx.generics(im.gt, 0, false);
    }
    fx.enter_impl(im, Some(ti.tr), ti.args);
    for &(n, x, _) in g.items(im) {
        if dk(x) != d::ATYPE {
            continue;
        }
        fx.p = g.type_at[di(x)];
        // One that the trait does not have was told: as number 0 it would get the place of an item of another impl.
        let of_trait = g.names.get(Owner::of_trait(ti.tr), n).ty;
        if dk(of_trait) != d::ATYPE {
            continue;
        }
        let it = ATyId::of(of_trait);
        fx.same_lifetimes(it);
        let plain = g.tok(fx.p) == lex::k::EQ && g.atys[it].np == 0;
        if plain {
            fx.p += 1;
        } else {
            fx.gat_value(im, id, it);
        }
        (fx.impls, fx.stands) = (
            if fx.has_feat(Feature::ImplTraitInAssocType) || inside() {
                fx::opaque::RET | fx::opaque::ALI
            } else {
                0
            },
            Stands::Impl(id),
        );
        let at = fx.p;
        let ty = fx.ty_unsized();
        fx.impls = 0;
        g.check_area(ti.tr, ti.args, ty, fx.p - 1);
        if g.mine(at) && (at..fx.p).any(|q| g.tok(q) == lex::kw(lex::s::AS)) {
            check_projected(g, fx, &ti, at);
        }
        if !ty.is_local() && g.lacking(ty) && !g.atys[it].rlx && !fx.granted(g.lang_tr(glob::La::TSIZED), ty) {
            let msg = format!("the size for values of type `{}` cannot be known at compilation time", g.tyname(ty));
            fail(at, msg);
        }
        let own = if plain {
            None
        } else {
            g.wheres
                .lock()
                .unwrap()
                .last()
                .filter(|w| (w.0, w.1) == (id, it) && w.3 != 0)
                .map(|w| (w.3, w.2.clone()))
        };
        if ti.rlx != 0 && ti.rlx != !0 || own.is_some() {
            let (r, l) = own.unwrap_or_default();
            fx.open_value(&ti, it, ty, r, &l);
        }
        if plain && g.tok(fx.p) == lex::kw(lex::s::WHERE) {
            fx.p = g.type_at[di(x)];
            fx.gat_value(im, id, it);
            fx.ty_unsized();
        } else if g.tok(fx.p) != lex::k::SEMI && plain {
            fail(fx.p, "expected `;`");
        }
        if g.atys[it].np != 0 {
            fx.generics(im.gt, 0, false);
            fx.gat = 0;
        }
        g.iitems
            .set((ti.items + g.iitem(g.names.get(Owner::of_trait(ti.tr), n).ty, ti.tr)) as usize, ImplItem::of_ty(ty));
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
            p += 2 + g.tok(p + 1).payload();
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
    while g.tok(p).kind() != k::LC {
        if g.tok(p) == k::EOF {
            return false;
        }
        p += if matches!(g.tok(p).kind(), k::LP | k::LB) {
            g.tok(p).payload() + 1
        } else {
            1
        };
    }
    let end = p + g.tok(p).payload();
    p += 1;
    while p < end {
        let mut has = false;
        while g.tok(p) == k::HASH {
            has |= g.tok(p + 2) == lex::tok(k::IDENT, s);
            p += 2 + g.tok(p + 1).payload();
        }
        let mut c = false;
        while p < end {
            c |= g.tok(p) == lex::kw(lex::s::CONST) && g.tok(p + 1).kind() == k::IDENT;
            let t = g.tok(p).kind();
            p += if matches!(t, k::LP | k::LB | k::LC) {
                g.tok(p).payload() + 1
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
pub fn inherent_impl(g: &G, fx: &mut Fx, im: &Impl, clash: &mut Vec<(Ty, u32, Def)>) {
    fx.reset();
    (fx.p, fx.module, fx.self_ty) = (im.ty_tok, im.module, Ty::NONE);
    (fx.rlx, fx.szd) = (0, 0);
    let np = if im.gt != 0 {
        fx.enter_impl(im, None, t::UNIT);
        fx.generics(im.gt, 0, false).1
    } else {
        0
    };
    let mut own = g.core.peek().0 == g.root.peek() || g.feat(Feature::RustcAttrs) && allowed(g, im);
    let ty = if own || g.feat(Feature::ExternTypes) || g.edition(fx.p) < "2021" || {
        let mut q = fx.p;
        while g.tok(q).kind() == lex::k::NTO {
            q += 1;
        }
        g.tok(q) == lex::kw(lex::s::DYN) || g.tok(q).kind() == lex::k::LP
    } {
        fx.ty_unsized()
    } else {
        fx.ty()
    };
    let object = mods(ty) == 0 && matches!(g.itself(ty), Some(Tk::Dyn(..)));
    if own && g.core.peek().0 != g.root.peek() && mods(ty) == 0 {
        if let Some((n, q)) = match g.tys[ty] {
            Tk::Dyn(d, _, _) => g.shape(d).0.map(|tr| {
                let t = &g.traits[tr];
                (t.name, t.tok)
            }),
            _ => g.adt(ty).map(|a| (a.name, a.tok)),
        } {
            own = open_to(g, n, q);
        }
    }
    if object && matches!(g.itself(ty), Some(Tk::Dyn(d, _, _)) if g.shape(d).0.is_none()) {
        fail(im.ty_tok, "cannot define inherent `impl` for a dyn auto trait");
    }
    if let Tk::Dyn(d, _, _) = g.kind(ty) {
        if object && !own && g.shape(d).0.is_some_and(|tr| tr < g.base.traits) {
            fail(im.ty_tok, "cannot define inherent `impl` for a type outside of the crate where the type is defined");
        }
    }
    if g.tok(fx.p).kind() != lex::k::LC && g.tok(fx.p) != lex::kw(lex::s::WHERE) {
        fail(fx.p, "expected `{`");
    }
    let mut l = vec![];
    fx.self_ty = ty;
    if im.gt != 0 {
        fx.impl_bounds(im.gt, &mut l);
    } else {
        fx.where_bounds(&mut l);
    }
    if fx.deferred {
        return;
    }
    let (b0, nb) = if l.is_empty() {
        (BoundId::default(), 0)
    } else {
        (g.bounds.extend(&l), l.len() as u16)
    };
    if mods(ty) != 0 && !(own && g.deref(ty).0 > MUTREF)
        || mods(ty) == 0
            && !matches!(g.itself(ty), Some(Tk::Struct(_) | Tk::Enum(_) | Tk::App(..)))
            && !(own
                && matches!(
                    g.itself(ty),
                    Some(Tk::Prim | Tk::Slice(_) | Tk::Array(..) | Tk::Tuple(..) | Tk::FnPtr(..))
                ))
            && !object
    {
        let named = matches!(g.kind(ty), Tk::Param(_) | Tk::Proj(..));
        let what = if mods(ty) == 0 && named {
            "no nominal type found for inherent implementation"
        } else if g.writes("rustc_attrs") {
            "cannot define inherent `impl` for primitive types outside of `core`"
        } else {
            "cannot define inherent `impl` for primitive types"
        };
        fail(im.ty_tok, what);
    }
    if !own && g.adt(ty).is_some_and(|a| g.older_type(a.ty)) {
        fail(im.ty_tok, "cannot define inherent `impl` for a type outside of the crate where the type is defined");
    }
    if let Some(i) = g.unsettled(ty, np, &l) {
        unconstrained(g, im.gt, i);
    }
    fx.rlx &= !fx.szd;
    fx.sized_bounds(&l, 0, im.ty_tok);
    if fx.rlx != 0 {
        fx.sized_args(ty, &l, im.ty_tok, false);
    }
    let has_args = matches!(g.kind(ty), Tk::App(..));
    if (nb != 0 || has_args) && !g.items(im).iter().any(|x| dk(x.1) == d::FN) {
        g.no_fns.lock().unwrap().push((b0, nb as u32, ty, im.ty_tok));
    }
    let owner = g.owner(ty);
    if np == 0 && g.hasj(ty) {
        g.selfj.lock().unwrap().extend(g.items(im).iter().map(|x| x.1));
    }
    for &(n, x, vis) in g.items(im) {
        if dk(x) == d::FN {
            let f = g.fns.at(FnId::of(x));
            f.vis = vis;
            f.self_ty = ty;
            f.igt = im.gt;
            (f.b0, f.nb, f.nib) = (b0, nb, nb);
        } else if dk(x) == d::CONST {
            let c = g.consts.at(ConstId::of(x));
            (c.self_ty, c.igt, c.np, c.b0, c.nb) = (ty, im.gt, np, b0, nb as u32);
            c.vis.set(vis);
            g.mark(n, 1);
        } else {
            fail(g.type_at[di(x)], "associated types are only allowed in impls of traits");
        }
        let y = if dk(x) == d::FN && g.in_traits(n) {
            mkdef(d::CANDS, g.cands.extend(&[Cand { def: x, next: 0 }]))
        } else {
            x
        };
        if (own || object) && g.adt(ty).is_none() {
            g.mark(n, 2);
        }
        if !g.names.at(Owner::of_type(owner), n).define(1, y, 0) {
            clash.push((owner, n, x));
        }
    }
}

/// The token of parameter `i` in the list at `gt`.
#[cold]
fn param_at(g: &G, gt: u32, i: u32) -> u32 {
    let mut l = vec![];
    g.generics(gt, |_, q| l.push(q));
    l[i as usize]
}

/// Nothing says what parameter `i` of the impl with the list at `gt` is.
#[cold]
fn unconstrained(g: &G, gt: u32, i: u32) -> ! {
    let q = param_at(g, gt, i);
    let name = g.tok(q).payload();
    let kind = if g.tok(q - 1) == lex::kw(lex::s::CONST) {
        "const"
    } else {
        "type"
    };
    fail(
        q,
        format!(
            "the {kind} parameter `{}` is not constrained by the impl trait, self type, or predicates",
            g.name(name)
        ),
    )
}
