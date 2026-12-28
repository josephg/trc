//! What the compiler knows by number.
use crate::{glob::*, lex};

/// The types, traits and fns that the compiler knows by number.
pub(super) fn builtin(g: &G) {
    g.names.get_mut().reserve(16);
    types(g);
    g.modules.push(Module::default());
    traits(g);
    output(g);
    fns(g);
}

fn types(g: &G) {
    let (pw, pk) = (g.pw, g.pk);
    for _ in 0..t::NPRIM {
        g.tys.push(Tk::Prim);
        g.natures.push(Told::new(Nature::NONE));
    }
    for (sz, kd) in [
        (0, 0),
        (0, 0),
        (1, 8),
        (4, 10),
        (16, 0),
        (1, 12),
        (2, 13),
        (4, 14),
        (8, 15),
        (pw, pk | 4),
        (1, 8),
        (2, 9),
        (4, 10),
        (8, 11),
        (pw, pk),
        (16, 0),
        (0, 0),
        (4, KF32),
        (8, KF64),
        (2, 9),
        (16, 0),
    ] {
        g.lay
            .push(Told::new(Layout { size: sz, lg: sz.max(1).trailing_zeros() as u8, kind: kd }));
    }
    for i in 0..t::NPARAM {
        g.tys.push(Tk::Param(i));
        g.natures.push(Told::new(Nature::PARAM));
        g.lay.push(Told::new(UNSET));
    }
}

fn traits(g: &G) {
    // `trait Clone { fn clone(&self) -> Self; } trait Copy: Clone {}`
    let own = Trait {
        lang: LangBits::NONE,
        name: lex::s::COPY,
        module: ModId::TOP,
        gt: 0,
        lt: 0,
        tok: 0,
        np: 1,
        f0: FCLONE,
        nf: 0,
        c0: ConstId::at(0),
        nc: 0,
        t0: ATyId::at(0),
        nt: 0,
        b0: g.bounds.push(Bound { tr: CLONE.into(), args: t::PARAM0 }),
        ns: 1,
        na: 1,
        nb: 1,
        state: BoundsAre::Read,
        sized: true,
        auto: false,
        uns: false,
        konst: true,
        spec: 0,
    };
    g.traits.push(own);
    g.traits.push(Trait { name: lex::s::CLONE, nf: 1, ns: 0, nb: 0, ..own });
    // `trait FnOnce<A> { type Output; } trait FnMut<A>: FnOnce<A> {} trait Fn<A>: FnMut<A> {}`
    let fa = g.intern_tuple(&[t::PARAM0, Ty::param(1)]);
    g.traits.push(Trait { name: lex::s::FNONCE, np: 2, nt: 1, ns: 0, nb: 0, ..own });
    for (name, up) in [(lex::s::FNMUT, FNONCE), (lex::s::TFN, FNMUT)] {
        g.traits
            .push(Trait { name, np: 2, b0: g.bounds.push(Bound { tr: up.into(), args: fa }), ..own });
    }
    // `trait Drop { fn drop(&mut self); }`
    g.traits
        .push(Trait { name: lex::s::TDROP, f0: FDROP, nf: 1, ns: 0, nb: 0, ..own });
}

/// `FnOnce::Output`
fn output(g: &G) {
    let x = g
        .atys
        .push(AType {
            name: lex::s::OUTPUT,
            of: Told::new(Giver::Trait(FNONCE).into()),
            tok: 0,
            b0: BoundId::default(),
            nb: 0,
            hid: Told::new(None),
            defines: Maybe::NONE,
            end: Told::new(None),
            gt: 0,
            np: 0,
            w0: BoundId::default(),
            nw: 0,
            rlx: false,
            sized: false,
            has_size: false,
            stands: StandsBits::RESULT,
            alias: Maybe::NONE,
        })
        .def();
    g.names.set(Owner::of_trait(FNONCE), lex::s::OUTPUT, 0, x);
}

/// The methods of these traits, and those that the compiler makes itself.
fn fns(g: &G) {
    let x = g
        .fns
        .push(Func {
            name: lex::s::FCLONE,
            module: ModId::TOP,
            self_ty: t::PARAM0,
            sig: 0,
            code: FnCodeBits::NONE,
            params: g.add_list(&[t::PARAM0.with_pointer(REF)]),
            ret: t::PARAM0,
            igt: 0,
            gt: 0,
            home: Home::Trait(CLONE).into(),
            b0: BoundId::default(),
            nb: 0,
            nig: 1,
            nib: 0,
            np: 1,
            has_self: true,
            sized: true,
            cabi: false,
            win: false,
            vari: false,
            asyn: false,
            unsaf: false,
            feat: false,
            inner: false,
            konst: false,
            track: false,
            anon: false,
            opaques: Maybe::NONE,
            imp: Maybe::NONE,
            gives: false,
            abi: 0,
            intr: 0,
            inl: 0,
            vis: Vis::EVERYWHERE,
        })
        .def();
    g.names.set(Owner::of_trait(CLONE), lex::s::FCLONE, 1, x);
    for _ in FCALL.bits()..FDROP.bits() {
        g.fns.push(Func {
            name: 0,
            home: Home::Trait(FN).into(),
            params: List::EMPTY,
            np: 1,
            sized: false,
            ..g.fns[FCLONE]
        });
    }
    g.fns.push(Func {
        name: lex::s::FDROP,
        home: Home::Trait(DROP).into(),
        params: g.add_list(&[t::PARAM0.with_pointer(MUTREF)]),
        ret: t::UNIT,
        ..g.fns[FCLONE]
    });
    g.names.set(Owner::of_trait(DROP), lex::s::FDROP, 1, FDROP.def());
    for _ in FMOVED.bits()..NBF.bits() {
        g.fns
            .push(Func { name: 0, home: HomeBits::OWN, params: List::EMPTY, ..g.fns[FCLONE] });
    }
    g.list_item(lex::s::FCLONE, g.titems.push(TItem { def: x, tr: CLONE, name: lex::s::FCLONE, n: 0 }));
}
