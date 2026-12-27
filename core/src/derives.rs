//! `#[derive(..)]`: the impls it stands for, and whether the fields have what is derived.
use crate::lex::Token;
use crate::marks::Extent;
use crate::{
    attr, fx,
    glob::{self, *},
    lex, mac,
};

/// Makes the headers of derived impls: trait and type, one fn without tokens, and a bound for each parameter.
/// Those of a crate that uses `derive_const` count as `const`, also where it says `derive`.
pub fn derives(g: &'static G) {
    let n: u32 = g.own_adts().map(|i| (g.adts[i].der & 127).count_ones()).sum();
    g.names.get_mut().reserve(n as usize);
    let hasher = g.syms.find("Hasher").map_or(COPY, |s| {
        let h = g.syms.find("hash").unwrap();
        TraitId::at(di(g.lookup(di(g.lookup(g.core.0, h, 0)) as u32, s, 0)) as u32)
    });
    // In core most are `derive_const`; programs without the feature are kept from them in `const_call`.
    let dconst = g.feat(mac::DERIVEC) || g.core.1 == u32::MAX;
    for i in g.own_adts() {
        let a = *g.adts.at(i);
        if a.np != 0 && (a.der & 127 != 0 || a.derive & 3 != 0) {
            g.generics(a.gt, |sym, q| {
                if sym == a.name {
                    fail(q, format!("type arguments are not allowed on type parameter `{}`", g.name(sym)));
                }
            });
        }
        if a.der & 127 == 0 {
            continue;
        }
        let l = params(a.np);
        let ty = if a.np == 0 { a.ty } else { g.intern_app(i, &l) };
        for (k, &(_, lang)) in DERIVES.iter().enumerate() {
            if a.der >> k & 1 == 0 {
                continue;
            }
            let tr = g.lang_tr(lang);
            let x = g.traits[tr];
            let args = if x.np == 1 { ty } else { g.intern_tuple(&[ty, ty]) };
            let mut skip = vec![];
            if a.gt & GC != 0 {
                g.generics(a.gt, |_, q| skip.push(g.tok(q - 1) == lex::kw(lex::s::CONST)));
            }
            let mut b: Vec<Bound> = l
                .iter()
                .enumerate()
                .filter(|x| skip.get(x.0) != Some(&true))
                .map(|x| x.1)
                .map(|t| Bound { tr: tr.into(), args: if x.np == 1 { *t } else { g.intern_tuple(&[*t, *t]) } })
                .collect();
            for (i, _) in skip.iter().enumerate().filter(|x| *x.1) {
                b.extend([COPY, CLONE].map(|tr| Bound { tr: tr.into(), args: l[i] }));
            }
            // It works on copies of the fields.
            if a.repr & attr::PACKED != 0 {
                b.extend(
                    l.iter()
                        .enumerate()
                        .filter(|x| skip.get(x.0) != Some(&true))
                        .map(|x| Bound { tr: COPY.into(), args: *x.1 }),
                );
            }
            // The value has no fields.
            if lang == La::DEFAULT && a.is_enum() {
                b.clear();
            }
            let hash = lang == La::HASH;
            let nb = b.len();
            if hash {
                b.push(Bound { tr: hasher.into(), args: Ty::param(a.np) });
            }
            let b0 = if b.is_empty() { 0 } else { g.bounds.extend(&b) };
            let id = TImplId::new(g.timpls.len());
            let mut items = vec![ImplItem::NONE; (x.nf + x.nc + x.nt) as usize];
            // Those of the real `Eq` have bodies.
            if x.nf != 0 && !g.fns[x.f0].has_body() {
                let r = ty.with_pointer(REF);
                let lt = |l: La| g.adts[g.lang_adt(l)].ty;
                let (ps, ret) = match lang {
                    La::DEFAULT => (vec![], ty),
                    La::HASH => (vec![r, Ty::param(a.np).with_pointer(MUTREF)], t::UNIT),
                    La::DEBUG => (
                        vec![r, lt(La::FORMATTER).with_pointer(MUTREF)],
                        g.intern_app(g.lang_adt(La::RESULT), &[t::UNIT, lt(La::FMT_ERROR)]),
                    ),
                    _ => (
                        vec![r, r],
                        if lang == La::EQ {
                            t::BOOL
                        } else {
                            let o = g.adts[g.lang_adt(La::ORDERING)].ty;
                            if lang == La::ORD {
                                o
                            } else {
                                g.intern_app(g.lang_adt(La::OPTION), &[o])
                            }
                        },
                    ),
                };
                let f = Func {
                    name: g.fns[x.f0].name,
                    module: a.module,
                    self_ty: ty,
                    sig: a.tok,
                    code: FnCode::Derived.into(),
                    params: g.add_list(&ps),
                    ret,
                    igt: a.gt,
                    gt: 0,
                    home: Home::Impl(id).into(),
                    b0,
                    nb: b.len() as u16,
                    nig: a.np as u16,
                    nib: 0,
                    np: (a.np + hash as u32) as u16,
                    has_self: !ps.is_empty(),
                    sized: false,
                    cabi: false,
                    win: false,
                    track: false,
                    vari: false,
                    asyn: false,
                    unsaf: false,
                    feat: false,
                    inner: false,
                    konst: dconst,
                    anon: false,
                    opaques: Maybe::NONE,
                    imp: 0,
                    forever: false,
                    still: false,
                    gives: false,
                    abi: 0,
                    intr: 0,
                    inl: 0,
                    vis: 0,
                };
                items[0] = g.fns.push(f).def().into();
            }
            let head = HEAD | g.head(ty);
            g.timpls.push(TImpl {
                tr,
                args,
                np: a.np,
                b0,
                nb: nb as u32,
                items: g.iitems.extend(&items),
                head,
                tok: a.tok,
                neg: false,
                part: false,
                konst: dconst,
                rlx: (0..a.np.min(64)).filter(|j| fx::relaxed(g, i, *j)).map(|j| 1 << j).sum(),
                dfl: false,
                par: Maybe::NONE,
            });
            g.list_impl(tr, head, id);
        }
    }
}

/// Calls `f` for the projections of parameters in `t`.
fn projs(g: &G, t: Ty, f: &mut dyn FnMut(Ty)) {
    match g.kind(t) {
        Tk::Proj(_, e) => {
            if g.hasp(t) {
                f(t.base());
            }
            projs(g, e, f)
        }
        Tk::Array(e, _) | Tk::Slice(e) | Tk::Ptr(e) | Tk::FnPtr(e, _) => projs(g, e, f),
        Tk::Tuple(a) | Tk::App(_, a) => {
            for e in g.list(a) {
                projs(g, *e, f);
            }
        }
        _ => {}
    }
}

/// Finds `Adt::asks` of the types that derive `Copy` or `Clone`. There are no impls for these, that would have them as
/// bounds.
pub fn asks(g: &'static G) {
    for i in g.own_adts() {
        let a = g.adts[i];
        if a.np == 0 || a.derive & 3 == 0 {
            continue;
        }
        g.alone(|| {
            let mut l: Vec<Ty> = vec![];
            for (k, f) in g.fields.slice(a.f0 as usize, a.nf as usize).iter().enumerate() {
                let mut told = None;
                projs(g, f.ty, &mut |t| {
                    if !l.contains(&t) && *told.get_or_insert_with(|| attr::names_types_of(g, &a, k as u32)) {
                        l.push(t);
                    }
                });
            }
            if !l.is_empty() {
                let x = g.adts.at(i);
                x.asks = g.add_list(&l);
            }
        });
    }
}
thread_local!(static DEEP: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
impl G {
    /// Has all that a derived impl of `tr` for `t` asks for beside the type parameters? See `Adt::asks`.
    #[cold]
    pub fn asked_held(&self, tr: TraitId, t: Ty, env: &[Bound], depth: u32) -> bool {
        let Some(Tk::App(d, a)) = self.itself(t) else {
            return true;
        };
        let (x, args) = (&self.adts[d], self.list(a));
        // A type may come back to itself this way.
        if DEEP.get() > 64 {
            return true;
        }
        struct Back;
        impl Drop for Back {
            fn drop(&mut self) {
                DEEP.set(DEEP.get() - 1);
            }
        }
        DEEP.set(DEEP.get() + 1);
        let _back = Back;
        let l = self.list(x.asks);
        l.iter().all(|t| self.follows(tr.into(), self.subst(*t, args), env, depth + 1))
    }
}

/// A derived impl has the bounds of its struct or enum too, and one for each projection in the type of a field.
pub fn derived_bounds(g: &'static G, from: TImplId) {
    for i in g.own_timpls().skip_while(|i| *i < from) {
        let im = g.timpls[i];
        if im.np == 0 {
            continue;
        }
        let np = g.traits[im.tr].np;
        let a = g.adt(g.trargs(im.tr, &im.args)[0]).unwrap();
        let mut b = g.bounds.slice(im.b0 as usize, im.nb as usize).to_vec();
        b.extend(g.bounds.slice(a.b0 as usize, a.nb as usize));
        // The value that is the default has no fields.
        let nf = if a.is_enum() && im.tr == g.lang_tr(La::DEFAULT) {
            0
        } else {
            a.nf
        };
        for (k, f) in g.fields.slice(a.f0 as usize, nf as usize).iter().enumerate() {
            let mut told = None;
            projs(g, f.ty, &mut |t| {
                if !*told.get_or_insert_with(|| attr::names_types_of(g, a, k as u32)) {
                    return;
                }
                let x = Bound { tr: im.tr.into(), args: if np == 1 { t } else { g.intern_tuple(&[t, t]) } };
                if !b.iter().any(|y| (y.tr, y.args) == (x.tr, x.args)) {
                    b.push(x);
                }
            });
        }
        if b.len() == im.nb as usize {
            continue;
        }
        let nb = b.len() as u32;
        // Those of the fn come after them.
        let f = (g.traits[im.tr].nf != 0 && g.iitems[im.items as usize].is_some())
            .then(|| g.fns.at(FnId::of(g.iitems[im.items as usize].def())));
        if let Some(f) = &f {
            b.extend(g.bounds.slice((f.b0 + im.nb) as usize, f.nb as usize - im.nb as usize));
        }
        let b0 = g.bounds.extend(&b);
        let x = g.timpls.at(i);
        (x.b0, x.nb) = (b0, nb);
        if let Some(f) = f {
            (f.b0, f.nb) = (b0, b.len() as u16);
        }
    }
}

/// Is `name` in a `derive_const` of `a`?
#[cold]
fn derived_const(g: &G, a: &glob::Adt, name: &str) -> bool {
    use lex::k;
    let mut q = a.tok - 1;
    while q > 1 && !matches!(g.tok(q).kind(), k::RC | k::SEMI | k::EOF) {
        q -= 1;
        if g.tok(q) == lex::tok(k::IDENT, lex::s::DERIVE_CONST) {
            return (q + 2..q + 1 + g.tok(q + 1).payload())
                .any(|i| g.tok(i).kind() == k::IDENT && g.name(g.tok(i).payload()) == name);
        }
    }
    false
}

/// What is derived must hold for every field.
pub fn derived_fields(g: &'static G, fx: &mut fx::Fx, from: TImplId) {
    for i in g.own_timpls().skip_while(|i| *i < from) {
        fx.alone(|fx| {
            let im = g.timpls[i];
            let (ty, np) = (g.trargs(im.tr, &im.args)[0], g.traits[im.tr].np);
            let a = g.adt(ty).unwrap();
            if a.is_enum() && im.tr == g.lang_tr(La::DEFAULT) {
                return;
            }
            let l = if let Some(Tk::App(_, s)) = g.itself(ty) {
                g.list(s)
            } else {
                &[]
            };
            fx.enter_wf(im.b0, im.nb, None, im.tok);
            // Traits that it stands on may be written by hand, with other bounds.
            let bit = DERIVES.iter().position(|d| g.lang_tr(d.1) == im.tr).unwrap();
            for k in [&[][..], &[0], &[0], &[1, 2], &[], &[], &[]][bit] {
                if a.der >> k & 1 != 0 {
                    continue;
                }
                let up = g.lang_tr(DERIVES[*k].1);
                fx.demand(
                    up.into(),
                    if g.traits[up].np == 1 {
                        ty
                    } else {
                        g.intern_tuple(&[ty, ty])
                    },
                    attr::name_at(g, a),
                );
            }
            let konst = g.feat(mac::DERIVEC) && !g.in_lib(g.root.peek()) && derived_const(g, a, DERIVES[bit].0);
            attr::each_field(g, a, false, |f| {
                let t = fx.nz(g.subst(f.ty, l));
                if konst
                    && g.adt(t).is_some()
                    && g.select(im.tr, if np == 1 { t } else { g.intern_tuple(&[t, t]) }, 0)
                        .is_some_and(|x| !g.timpls[x.im].konst)
                {
                    fail(
                        a.tok - 1,
                        format!(
                            "cannot call the non-const `{}` of `{}` in constant functions",
                            DERIVES[bit].0,
                            g.tyname(t)
                        ),
                    );
                }
                fx.piece(|fx| {
                    if g.lenient.on && im.tr == g.lang_tr(La::EQ) {
                        fx.compared_by_derive(t, a.is_enum(), a.tok - 1);
                    }
                    fx.demand(im.tr.into(), if np == 1 { t } else { g.intern_tuple(&[t, t]) }, a.tok - 1);
                    if a.repr & attr::PACKED != 0 && im.tr != g.lang_tr(La::DEFAULT) {
                        fx.demand(COPY.into(), t, a.tok - 1);
                    }
                });
            });
        });
    }
}

/// What is `Copy` must be `Clone`, have no `drop`, and only fields that are `Copy`. For what is derived, only the first
/// is checked here.
pub fn copies(g: &'static G, fx: &mut fx::Fx) {
    for i in g.own_adts() {
        fx.alone(|fx| {
            let a = &g.adts[i];
            if a.derive & 3 == 1 << CLONE.bits() && a.repr & attr::PACKED != 0 {
                fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
                fx.assume_all(
                    &(0..a.np)
                        .map(|i| Bound { tr: COPY.into(), args: Ty::param(i) })
                        .collect::<Vec<_>>(),
                );
                attr::each_field(g, a, false, |f| {
                    let t = fx.nz(f.ty);
                    fx.demand(COPY.into(), t, a.tok - 1);
                });
            }
            if a.derive & 3 != 1 << COPY.bits() {
                return;
            }
            let l = params(a.np);
            fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
            fx.assume_all(&l.iter().map(|t| Bound { tr: COPY.into(), args: *t }).collect::<Vec<_>>());
            fx.demand(CLONE.into(), if a.np == 0 { a.ty } else { g.intern_app(i, &l) }, a.tok - 1);
        });
    }
    for i in g.own_timpls() {
        fx.alone(|fx| {
            let im = g.timpls[i];
            if im.tr != COPY || im.neg {
                return;
            }
            let Some(a) = (if mods(im.args) == 0 { g.adt(im.args) } else { None }) else {
                return;
            };
            if a.drop.is_some() {
                fail(im.tok, "the trait `Copy` cannot be implemented for this type; the type has a destructor");
            }
            let l = if let Some(Tk::App(_, s)) = g.itself(im.args) {
                g.list(s)
            } else {
                &[]
            };
            fx.enter_wf(im.b0, im.nb, None, im.tok);
            let mut lacking = vec![];
            for (number, f) in g.fields.slice(a.f0 as usize, a.nf as usize).iter().enumerate() {
                let t = fx.nz(g.subst(f.ty, l));
                if fx.builtin(COPY, t) != Answer::Yes {
                    lacking.push(number);
                }
            }
            if !lacking.is_empty() {
                fields_not_copy(g, a, im.tok, &lacking).raise();
            }
        });
    }
}

/// Where `Copy` or `Clone` is derived, all fields must have it if the parameters do.
pub fn copy_fields(g: &'static G, fx: &mut fx::Fx) {
    // Most fields, without `Fx`: they derive what is asked for themselves.
    let easy = |t: Ty, d: u8| {
        if mods(t) != 0 {
            g.deref(t).0 != MUTREF
        } else {
            t.is_prim()
                || matches!(g.itself(t), Some(Tk::Struct(a) | Tk::Enum(a))
                    if g.adts[a].derive & (d | 3 << HAND) == d)
        }
    };
    for a in g.adts.slice(g.base.adts, g.own_adts().len()) {
        fx.alone(|fx| {
            let d = a.derive & 3;
            if d == 0 {
                return;
            }
            let fs = g.fields.slice(a.f0 as usize, a.nf as usize);
            if fs.iter().all(|f| easy(f.ty, d)) {
                return;
            }
            for tr in [CLONE, COPY] {
                // What a union does is said in `unions`.
                if a.derive >> tr.bits() & 1 == 0 || tr == CLONE && a.repr & attr::UNION != 0 {
                    continue;
                }
                fx.enter_wf(a.b0, a.nb, None, a.tok - 1);
                // As in `derived_bounds`.
                let mut l: Vec<_> = (0..a.np).map(|i| Bound { tr: tr.into(), args: Ty::param(i) }).collect();
                for (k, f) in fs.iter().enumerate().filter(|_| a.np != 0) {
                    let mut told = None;
                    projs(g, f.ty, &mut |t| {
                        if *told.get_or_insert_with(|| attr::names_types_of(g, a, k as u32)) {
                            l.push(Bound { tr: tr.into(), args: t });
                        }
                    });
                }
                fx.assume_all(&l);
                let mut lacking = vec![];
                let mut number = 0;
                attr::each_field(g, a, false, |f| {
                    number += 1;
                    if easy(f.ty, d) {
                        return;
                    }
                    let t = fx.nz(f.ty);
                    if tr == CLONE {
                        return fx.piece(|fx| {
                            if fx.builtin(CLONE, t) != Answer::Yes {
                                g.unmet(crate::fail::Written::at(a.tok - 1), CLONE, t).raise();
                            }
                        });
                    }
                    if fx.builtin(tr, t) != Answer::Yes {
                        lacking.push(number - 1);
                    }
                });
                // That is said once, of the type.
                if !lacking.is_empty() {
                    fields_not_copy(g, a, a.tok - 1, &lacking).raise();
                }
            }
        });
    }
}

/// `Copy` cannot be implemented for `adt`, as the fields with these numbers have it not. `at` is in the head of the
/// impl, or of the type if it is derived.
#[cold]
fn fields_not_copy(g: &G, adt: &Adt, at: u32, lacking: &[usize]) -> CompileError {
    let mut error = not_copy(g, at, "");
    let fields = crate::fail::unless_wrong(|| crate::sizeless::written_fields(g, adt)).unwrap_or_default();
    if at == adt.tok - 1 {
        error.tok = attr::name_at(g, adt);
        let derive = attr::derive_at(g, error.tok, g.traits[COPY].name);
        error = error
            .marking(Extent::Token)
            .beside(derive, Extent::Token, "in this derive macro expansion");
    }
    for field in lacking.iter().filter_map(|number| fields.get(*number)) {
        error = error.beside(field.tok, field.extent, "this field does not implement `Copy`");
    }
    error
}

/// The error where `Copy` cannot be implemented by the impl, or derived for the type, with token `at` in its head.
#[cold]
pub fn not_copy(g: &G, at: u32, why: &str) -> CompileError {
    // The type of an impl, or the name of a type that derives it.
    let place = (at..at + 64)
        .take_while(|q| g.tok(*q).kind() != lex::k::LC)
        .find(|q| g.tok(*q) == lex::kw(lex::s::FOR))
        .map_or(at, |q| q + 1);
    CompileError::new(place, "the trait `Copy` cannot be implemented for this type")
        .with_code(204)
        .label(why)
}
