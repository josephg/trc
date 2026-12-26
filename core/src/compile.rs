//! Compiles one crate, from its text to the files that were asked for.
use crate::{
    attr, attrform, ceval,
    cg::{self, Gen},
    collect, crowd,
    decls::{flat_preludes, lang_items, names_that_drop, reveal_impls, signatures},
    drive::{lacking, named, superfluous, test_named, Job, AGAIN, DROPS, MORE},
    dump, fx,
    glob::{self, *},
    image::{self, Crate},
    inline, inside,
    instances::{instances, own_body, seen, DUMP},
    lex, life,
    link::{self, FnPlace},
    lint,
    load::{self, X0},
    mac, mention, opt, opts,
    par::{self, par},
    pm, pre, prelude_of, realstd,
    report::{at_end_of_root, end_of_root, foreign_main, no_main, report, tell},
    routines, subt, target, uncalled,
    util::{self, *},
};
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::Mutex;
use std::time::Instant;

/// For each fn `rt_..`: its name, code, signature on wasm, and relocations, whose targets are such fns too, or the
/// panic routine.
fn print_routines<C: Gen>(g: &G, cgs: &[C], batches: &[link::Batch], fnpos: &VArr<FnPlace>) {
    let l: Vec<usize> = (g.base.fns as usize..g.fns.len())
        .filter(|f| g.fns[*f].body != 0 && g.name(g.fns[*f].name).starts_with("rt_"))
        .collect();
    println!("{} {}", g.target.arch as u32, l.len());
    for &f in &l {
        let Some((batch, s)) = fnpos[f].batch() else { continue };
        let b = batches[batch as usize];
        let c = &cgs[b.worker as usize];
        let e = (b.first_fn..b.end_fn)
            .filter(|x| g.fns[*x as usize].body != 0)
            .filter_map(|x| fnpos[x as usize].batch())
            .map(|x| x.1)
            .filter(|x| *x > s)
            .min()
            .unwrap_or(b.end);
        let hex: String = unsafe { std::slice::from_raw_parts(c.code().p.add(s as usize), (e - s) as usize) }
            .iter()
            .map(|x| format!("{x:02x}"))
            .collect();
        let rel: Vec<String> = c.relocs()[b.first_reloc as usize..b.end_reloc as usize]
            .iter()
            .filter(|r| (s..e).contains(&r.at))
            .map(|r| {
                format!(
                    "{}:{}",
                    r.at - s,
                    if r.target == cg::RPANIC {
                        NONE
                    } else {
                        {
                            let t = if r.target & RINST != 0 {
                                g.insts[(r.target & (RINST - 1)) as usize].f - FRT
                            } else {
                                NONE
                            };
                            l.iter().position(|x| {
                                if t != NONE {
                                    g.name(g.fns[*x].name)[3..] == *routines::NAMES[t as usize]
                                } else {
                                    *x == r.target as usize
                                }
                            })
                        }
                        .unwrap_or_else(|| {
                            panic!("a routine may only call others: {:x} in {}", r.target, g.name(g.fns[f].name))
                        }) as u32
                    }
                )
            })
            .collect();
        println!(
            "{} {} {} {} {} {}",
            g.name(g.fns[f].name),
            hex,
            c.sig_at(s),
            rel.join(","),
            c.sites().up_of(s),
            c.unw().word_of(s)
        );
    }
}

/// What a crate of macros may have in it, and the signatures of its macros.
#[cold]
pub fn macro_crate(g: &'static G, fx: &mut fx::Fx) {
    use lex::{k, kw, s};
    let is_pub = |p: u32| g.tok(p) == kw(s::PUB) && g.tok(p + 1) & 63 != k::LP;
    let macs = g.mac_fns();
    if !*g.testing {
        let fns = g
            .fns
            .slice(g.base.fns as usize, g.fns.len() - g.base.fns as usize)
            .iter()
            .enumerate();
        let fns = fns
            .filter(|(i, f)| {
                f.module == *g.root
                    && f.self_ty == NONE
                    && f.tr == 0
                    && f.import == 0
                    && f.body != 0
                    && is_pub(quals(g, f.sig) - 1)
                    && !macs.iter().any(|m| m.f == g.base.fns + *i as u32)
            })
            .map(|(_, f)| f.sig - 1);
        let adts = g
            .adts
            .slice(g.base.adts as usize, g.adts.len() - g.base.adts as usize)
            .iter()
            .filter(|a| a.module == *g.root && a.vis == 0)
            .map(|a| a.tok);
        let uses = (0..g.imports.len())
            .map(|i| &g.imports[i])
            .filter(|i| i.module == *g.root && i.vis == 0 && i.flags & glob::XCRATE == 0)
            .map(|i| i.tok);
        if let Some(p) = fns.chain(adts).chain(uses).min() {
            fail(
                p,
                "`proc-macro` crate types currently cannot export any items other than functions tagged with \
                `#[proc_macro]`, `#[proc_macro_derive]`, or `#[proc_macro_attribute]`",
            );
        }
    }
    let exported = (g.base.macs as usize..g.mac.list.len())
        .map(|i| g.mac_of(i))
        .filter(|m| m.exported && g.own(m.open) && g.tok(m.open - 2) != kw(s::MACRO));
    if let Some(p) = exported.map(|m| m.open - 3).min() {
        fail(p, "cannot export macro_rules! macros from a `proc-macro` crate type currently");
    }
    let ts = g.token_stream();
    for m in &macs {
        let (mf, n) =
            (g.fns[m.f as usize], ["", "proc_macro", "proc_macro_attribute", "proc_macro_derive"][m.kind as usize]);
        if mf.module != *g.root || mf.self_ty != NONE || mf.tr != 0 {
            fail(mf.sig, format!("functions tagged with `#[{n}]` must currently reside in the root of the crate"));
        }
        if !is_pub(quals(g, mf.sig) - 1) {
            fail(mf.sig, format!("functions tagged with `#[{n}]` must be `pub`"));
        }
        if m.kind == 2 && matches!(&m.name[..], "cfg" | "cfg_attr") {
            fail(mf.sig, format!("name `{}` is reserved in attribute namespace", m.name));
        }
        // Its own parameters may stand for a `TokenStream`.
        let l = g.tylist.slice(mf.params as usize, mf.nparams as usize);
        let fits = l.iter().chain([&mf.ret]).all(|t| {
            let t = fx.nz(*t);
            t == ts || matches!(g.tys[t as usize], Tk::Param(..))
        });
        if mf.unsaf || mf.cabi || mf.asyn || l.len() != 1 + (m.kind == 2) as usize || !fits {
            fail(
                mf.sig,
                format!(
                    "{} macro has incorrect signature",
                    ["", "function-like proc", "attribute proc", "derive proc"][m.kind as usize]
                ),
            );
        }
    }
    for (i, m) in macs.iter().enumerate() {
        // Where it says its name.
        let mine = if m.kind == 3 {
            m.at + 2
        } else {
            g.fns[m.f as usize].sig - 1
        };
        let other = g.names.get(*g.root, mac::MACSYM | g.tok(mine) >> 6).ty;
        let at = if macs[..i].iter().any(|x| x.name == m.name) {
            mine
        } else if dk(other) == d::MACRO && g.own(g.mac_of(di(other)).open) {
            g.mac_of(di(other)).open.max(mine)
        } else {
            continue;
        };
        fail(at, format!("the name `{}` is defined multiple times", m.name));
    }
}

/// Where `const unsafe extern "C" fn` begins of the fn whose parameters are at `q`.
fn quals(g: &G, mut q: u32) -> u32 {
    use lex::{kw, s};
    while g.tok(q) != kw(s::FN) {
        q -= 1;
    }
    while g.tok(q - 1) & 63 == lex::k::STR
        || [s::UNSAFE, s::EXTERN, s::CONST, s::ASYNC]
            .iter()
            .any(|k| g.tok(q - 1) == kw(*k))
    {
        q -= 1;
    }
    q
}

/// The types, traits and fns that the compiler knows by number.
fn builtin(g: &G) {
    let (pw, pk) = (g.pw, g.pk);
    g.names.get_mut().reserve(16);
    for _ in 0..t::NPRIM {
        g.tys.push(Tk::Prim);
        g.gp.push(0);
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
            .push(Layout { size: sz, lg: sz.max(1).trailing_zeros() as u8, kind: kd }.pack());
    }
    for i in 0..t::NPARAM {
        g.tys.push(Tk::Param(i));
        g.gp.push(1);
        g.lay.push(Layout { size: u32::MAX, lg: 0, kind: 0 }.pack());
    }
    g.modules.push(Module::default());
    // `trait Clone { fn clone(&self) -> Self; } trait Copy: Clone {}`
    let own = Trait {
        lang: 0,
        name: lex::s::COPY,
        module: 0,
        gt: 0,
        lt: 0,
        tok: 0,
        np: 1,
        f0: 0,
        nf: 0,
        c0: 0,
        nc: 0,
        t0: 0,
        nt: 0,
        b0: g.bounds.push(Bound { tr: CLONE, args: t::PARAM0 }),
        ns: 1,
        na: 1,
        nb: 1,
        state: 2,
        sized: true,
        auto: false,
        uns: false,
        konst: true,
        spec: 0,
    };
    g.traits.push(own);
    g.traits.push(Trait { name: lex::s::CLONE, nf: 1, ns: 0, nb: 0, ..own });
    // `trait FnOnce<A> { type Output; } trait FnMut<A>: FnOnce<A> {} trait Fn<A>: FnMut<A> {}`
    let fa = g.intern_tuple(&[t::PARAM0, t::PARAM0 + 1]);
    g.traits.push(Trait { name: lex::s::FNONCE, np: 2, nt: 1, ns: 0, nb: 0, ..own });
    for (name, up) in [(lex::s::FNMUT, FNONCE), (lex::s::TFN, FNMUT)] {
        g.traits
            .push(Trait { name, np: 2, b0: g.bounds.push(Bound { tr: up, args: fa }), ..own });
    }
    // `trait Drop { fn drop(&mut self); }`
    g.traits
        .push(Trait { name: lex::s::TDROP, f0: FDROP, nf: 1, ns: 0, nb: 0, ..own });
    let x = mkdef(
        d::ATYPE,
        g.atys.push(AType {
            name: lex::s::OUTPUT,
            tr: FNONCE,
            tok: 0,
            b0: 0,
            nb: 0,
            hid: 0,
            gt: 0,
            np: 0,
            w0: 0,
            nw: 0,
            rlx: false,
            sized: false,
            al: 0,
        }),
    );
    g.names.set(TROWN | FNONCE, lex::s::OUTPUT, 0, x);
    let x = mkdef(
        d::FN,
        g.fns.push(Func {
            name: lex::s::FCLONE,
            module: 0,
            self_ty: t::PARAM0,
            sig: 0,
            body: 0,
            params: g.tylist.push(t::PARAM0 | REF << 24),
            nparams: 1,
            ret: t::PARAM0,
            import: 0,
            igt: 0,
            gt: 0,
            tr: CLONE + 1,
            b0: 0,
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
            opaques: 0,
            imp: 0,
            forever: false,
            still: false,
            gives: false,
            intr: 0,
            inl: 0,
            vis: 0,
        }),
    );
    g.names.set(TROWN | CLONE, lex::s::FCLONE, 1, x);
    for _ in FCALL..FDROP {
        g.fns
            .push(Func { name: 0, tr: FN + 1, nparams: 0, np: 1, sized: false, ..g.fns[FCLONE as usize] });
    }
    g.fns.push(Func {
        name: lex::s::FDROP,
        tr: DROP + 1,
        params: g.tylist.push(t::PARAM0 | MUTREF << 24),
        ret: t::UNIT,
        ..g.fns[FCLONE as usize]
    });
    g.names.set(TROWN | DROP, lex::s::FDROP, 1, mkdef(d::FN, FDROP));
    for _ in FMOVED..NBF {
        g.fns.push(Func { name: 0, tr: 0, nparams: 0, ..g.fns[FCLONE as usize] });
    }
    g.list_item(lex::s::FCLONE, g.titems.push(TItem { def: x, tr: CLONE, next: 0, n: 0 }));
}

/// What tells a crate from others: all that it is made from. Not in which image, or by how many threads.
fn crate_id(g: &G, c: &Crate, libs: &[(String, u64)], files: &[&load::File]) -> u64 {
    let mut b: Vec<u8> = image::ID.to_le_bytes().to_vec();
    let mut s = |x: &str| {
        b.extend(x.len().to_le_bytes());
        b.extend(x.as_bytes());
    };
    for x in [g.target.name, &c.name, &c.metadata, &c.edition] {
        s(x);
    }
    for x in &c.remap {
        s(&x.0);
        s(&x.1);
    }
    for x in c.cfgs() {
        s(x);
    }
    s(if c.outer { "outer" } else { "" });
    for (n, k) in libs {
        s(n);
        s(&k.to_string());
    }
    s("");
    for (n, id) in &c.externs {
        s(n);
        s(&id.to_string());
    }
    // A set of libraries lies where other projects find it: the macros that it asks must be those of this one.
    for (n, p) in &c.procs {
        s(n);
        s(p);
        s(&std::fs::read(p).map_or(0, |b| image::hash(&b)).to_string());
    }
    for f in files {
        s(&f.path);
        s(&image::hash(&g.src[f.s..f.e]).to_string());
    }
    image::hash(&b)
}

pub fn compile<C: Gen + 'static>(Job { o, base, externs, procs, given, assets, drops }: Job) -> i32 {
    let (target, input, threads, time, trusted) = (o.target, o.input.as_str(), o.threads, o.time, given.is_some());
    let at = base.as_ref().map_or(image::Free::default(), |b| b.free());
    let t0 = Instant::now();
    let mut marks: Vec<(&str, f64)> = vec![];
    let mut last = t0;
    macro_rules! mark {
        ($n:expr) => {{
            let n = Instant::now();
            marks.push(($n, (n - last).as_secs_f64() * 1e3));
            last = n;
        }};
    }
    // Read.
    let (src, len) = match match &given {
        None => match realstd::patched(input) {
            None => util::map_file(input, at.text, load::MADE + mac::TEXT),
            Some(t) => t.map(|t| util::copied(t, at.text, load::MADE + mac::TEXT)),
        },
        Some(l) => Ok(util::copied(l[input], at.text, load::MADE + mac::TEXT)),
    } {
        Ok(v) => v,
        Err(e) => {
            opts::error(&format!("{input}: {e}"), "");
            return 1;
        }
    };
    if len < util::MUCH {
        util::huge_pages(false);
    }
    let more = threads == 0;
    // With several threads, symbols, types and tokens get their numbers and places by chance. Programs do not show it,
    // but images do; and those that anybody may make again must fit what stands on them. A part of the library: with
    // its code, which is made for the usual options. Nobody has it with others. One that is only there to join others
    // has none: that would be made anew each time, and of all below it.
    let making = !trusted
        && o.lib
        && if base.is_none() {
            o.name == "core"
        } else {
            inside() && realstd::with_code(&o.name)
        }
        && !o.rlib.is_empty()
        && o.loud
        && o.libopt;
    // For the images of the library the tables are to be small and in order, as every program reads them.
    let one = trusted || making || o.repro && o.lib;
    // Several threads make the code of core, alloc and std. That of the others is made in one order, so that they are
    // the same if they are made again.
    let wanted = if making && base.is_some() && !matches!(&o.name[..], "alloc" | "std") {
        1
    } else if making && more {
        std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
    } else if more {
        if len < 32 << 10 {
            1
        } else {
            8.min(1 + len / (32 << 10))
        }
    } else {
        threads
    };
    let mut threads = if one { 1 } else { wanted };
    par::start(wanted); // they can start while the tables are set up
    mark!("read");
    // Typically 0.53 bytes of tokens per byte of source. Several threads leave gaps, and would wait for each other on
    // one huge page. Behind those of the root file is room for other files, the macros of `core` and expansions.
    let (own, room) = (len * 4, (2 * lex::XMAX - len + (load::MADE + mac::TEXT >> 6)) * 4);
    let toks = if threads > 1 {
        reserve(own + room)
    } else {
        reserve_more(at.toks * 4, own, len / 2, room)
    } as *mut u32;
    let nsym = base.as_ref().map_or(0, |b| b.nsym());
    // a token has at least a byte; macros make more than there is in the source
    let cap = at.text + len + nsym + (1 << 24);
    let (pw, pk) = (1u32 << target.lg, 8 | target.lg);
    static GS: AtomicUsize = AtomicUsize::new(1);
    let g = G {
        id: GS.fetch_add(1, Relaxed),
        allocs: Default::default(),
        pbatch: VArr::new(1 << 26),
        firsts: Default::default(),
        old: Phase::new(pre::Old::default()),
        libopt: o.libopt,
        bck: if making { 0 } else { o.bck },
        nll: o.nll,
        ub: if making { !o.bare } else { o.asserts && !o.routines },
        opt: if making {
            opt::Opt { on: o.opt.on & !opt::WRAP | if o.bare { opt::WRAP } else { 0 }, ..o.opt }
        } else {
            o.opt
        },
        short: if o.opt.has(opt::INLINE) && !o.bin.is_empty() {
            8 * o.opt.limit
        } else {
            0
        },
        done: Default::default(),
        nakeds: Default::default(),
        gats: Default::default(),
        target,
        features: o.features.clone(),
        pw,
        pk,
        src,
        toks,
        syms: Phase::new(lex::Syms::new(len, nsym)),
        path: input.to_string(),
        files: load::Files::new(at, len),
        vispaths: Default::default(),
        lifes: Default::default(),
        lifeq: Default::default(),
        exports: Default::default(),
        libs: Default::default(),
        others: Phase::new(true),
        staged: Phase::new(0),
        has_static: Phase::new(false),
        lasts: Default::default(),
        bigs: Default::default(),
        galloc: Default::default(),
        customs: Default::default(),
        std: Default::default(),
        unseen: Phase::new(Unseen { name: false, alloc: NONE, std: NONE }),
        definers: Default::default(),
        aliased: Default::default(),
        kdefs: Default::default(),
        uses: Default::default(),
        oimpls: Default::default(),
        dumps: Default::default(),
        forced: Default::default(),
        reading: Default::default(),
        weaks: Default::default(),
        marks: Default::default(),
        later: Default::default(),
        bare: Default::default(),
        owned: Default::default(),
        ctors: Default::default(),
        tys: VArr::new(LOCAL as usize),
        strict: Phase::new(false),
        said: Default::default(),
        unsure: Default::default(),
        cmarks: Default::default(),
        stabs: Default::default(),
        lintat: Default::default(),
        docmacs: Default::default(),
        lint: Default::default(),
        lay: VArr::new(LOCAL as usize),
        tylist: VArr::new(cap * 2),
        tymap: Default::default(),
        gp: VArr::new(LOCAL as usize),
        appoff: VArr::new(LOCAL as usize),
        offs: VArr::new(1 << 26),
        shapes: VArr::new(1 << 24),
        dynuse: Default::default(),
        dynb: VArr::new(LOCAL as usize),
        shapemap: Default::default(),
        vtabs: Default::default(),
        lxi: VArr::new(LOCAL as usize),
        lxs: VArr::new(LOCAL as usize),
        insts: VArr::new(1 << 26),
        instmap: Default::default(),
        gbodies: VArr::new(cap),
        wclos: Default::default(),
        wbodies: Default::default(),
        arena: if threads > 2 {
            VArr::new(1 << 31)
        } else {
            VArr::large(1 << 31)
        },
        clos: VArr::new(cap),
        leaks: Default::default(),
        wheres: Default::default(),
        binders: Default::default(),
        flats: Default::default(),
        aldyns: Default::default(),
        procmac: Phase::new(o.procmac),
        testing: Phase::new(o.test),
        tests: Default::default(),
        lates: Mutex::new(vec![]),
        seen: Default::default(),
        fnobjs: Default::default(),
        modules: VArr::new(cap),
        globs: VArr::new(cap),
        fields: VArr::new(cap),
        adts: VArr::new(cap),
        variants: VArr::new(cap),
        fns: VArr::new(cap),
        consts: VArr::new(cap),
        aliases: VArr::new(cap),
        imports: VArr::new(cap),
        steps: VArr::new(cap),
        impls: VArr::new(cap),
        lib_impls: VArr::new(cap),
        assoc: VArr::new(cap),
        names: Phase::new(Names::new()),
        patsym: VArr::new(cap),
        odds: Default::default(),
        selfj: Default::default(),
        cands: VArr::new(cap),
        inners: VArr::new(cap),
        traits: VArr::new(cap),
        bounds: VArr::new(cap * 4),
        timpls: VArr::new(cap),
        iitems: VArr::new(cap * 4),
        tsym: VArr::new(cap),
        titems: VArr::new(cap),
        crowds: crowd::Crowds::new(o.crowds),
        layout: o.layout,
        atys: VArr::new(cap),
        ready: Phase::new(0),
        sigs: Phase::new(false),
        core: Default::default(),
        prel: Phase::new(0),
        prelc: Phase::new([0; 4]),
        prels: Phase::new([0; 4]),
        intrm: Phase::new(NONE),
        lang: Phase::new([0; LANGS.len()]),
        dfn0: Phase::new(u32::MAX),
        adtb: Phase::new(false),
        wfs: false.into(),
        kinsts: VArr::new(1 << 24),
        kmap: Default::default(),
        declared: Default::default(),
        cells: Default::default(),
        klock: Default::default(),
        halt: false.into(),
        cbodies: Default::default(),
        cnums: Default::default(),
        kbodies: VArr::new(cap),
        sels: VArr::new(1 << 26),
        selmap: Default::default(),
        dr: Phase::new(false),
        alloc: Default::default(),
        mayd: Phase::new(drops),
        noisy: Default::default(),
        packed: Default::default(),
        unions: Default::default(),
        dflts: Default::default(),
        hc: Phase::new(false),
        stands: Phase::new(vec![]),
        nds: VArr::new(LOCAL as usize),
        dtarget: [VArr::new(LOCAL as usize), VArr::new(LOCAL as usize)],
        objs: VArr::new(1 << 24),
        objlock: Default::default(),
        strs: Default::default(),
        main: Phase::new(u32::MAX),
        start: Phase::new(NONE),
        nstr0: Phase::new(0),
        nstr1: Phase::new(0),
        tails: VArr::new(LOCAL as usize),
        nsym: Phase::new(0),
        side: Phase::new(std::ptr::null_mut()),
        sources: Phase::new(std::ptr::null_mut()),
        told: Default::default(),
        bodies: Default::default(),
        ready_lines: Default::default(),
        mac: Box::new(mac::Shared::new(load::MADE + mac::PRELUDE.len() + 128, cap)),
        cfg: Default::default(),
        root: Phase::new(0),
        base: Default::default(),
        direct: Phase::new(0),
        loud: o.loud,
        codeless: o.bin.is_empty() && o.rlib.is_empty() && o.ll.is_empty(),
        symbols: o.symbols,
        lines: o.lines || making && target.unwinds(),
        unwind: o.unwind || making && target.unwinds(),
        unwinds: o.target.unwinds(),
        aborts: o.aborts,
        unwind_fns: [const { std::sync::atomic::AtomicU32::new(NONE) }; 4],
        rt: o.routines,
        report: NONE.into(),
        lax: Default::default(),
        paths: Default::default(),
        recs: Default::default(),
        crates: Phase::new(vec![]),
        has_externs: Phase::new(false),
        e15: Phase::new((false, false)),
        given,
    };
    let g: &'static G = Box::leak(Box::new(g));
    let r = guard(|| {
        g.syms.get_mut().text_at(&g.mac.text.0, g.src, o.edition.as_str() >= "2021");
        g.syms.get_mut().e15 = o.edition == "2015";
        g.syms.get_mut().e24 = o.edition == "2024";
        g.syms.get_mut().blocks = unsafe { toks.add(2 * lex::XMAX) };
        if g.lines {
            g.syms.get_mut().places = (toks, util::reserve(X0 as usize * 4) as *mut u32);
        }
        // Before any name is seen: these have fixed numbers.
        match &base {
            Some(b) => b
                .load_syms(g)
                .unwrap_or_else(|e| fail(0, format!("cannot read `{}`: {e}", b.path))),
            None => g.syms.known(),
        }
    });
    if let Err(e) = r {
        report(g, &e);
        return 1;
    }
    // With several threads, one does this while the others lex.
    let rest = || {
        guard(|| {
            match &base {
                None => builtin(g),
                Some(b) => b.load(g).unwrap_or_else(|e| fail(0, format!("cannot read `{}`: {e}", b.path))),
            }
            let foreign = pm::enter(g, &procs);
            if *g.mac.procs {
                g.note_foreign();
            }
            let n = |l: usize| l as u32;
            *g.base.get_mut() = image::Base {
                fns: n(g.fns.len()),
                consts: n(g.consts.len()),
                adts: n(g.adts.len()),
                aliases: n(g.aliases.len()),
                traits: n(g.traits.len()),
                timpls: n(g.timpls.len()),
                impls: n(g.lib_impls.len()),
                tys: n(g.tys.len()),
                atys: n(g.atys.len()),
                bounds: n(g.bounds.len()),
                macs: n(g.mac.list.len()),
                objs: n(g.objs.len()).max(1),
                insts: n(g.insts.len()),
                clos: n(g.clos.len()),
                kinsts: n(g.kinsts.len()),
                tok: at.toks as u32,
                xtok: g.mac.xnext.0.load(Relaxed) as u32,
                dr: base.as_ref().is_some_and(|b| b.drops()),
            };
            g.old.get_mut().making = making;
            if making {
                g.old.get_mut().modules = u32::MAX;
            }
            // No code of an image fits if the program is made otherwise.
            let bare = base.as_ref().is_some_and(|b| b.bare());
            if g.opt.has(opt::WRAP) != bare || g.ub == bare {
                g.old.mask.fetch_or(pre::CHECKS, Relaxed);
            }
            if !o.pre || !o.loud {
                g.old.mask.fetch_or(pre::ALL, Relaxed);
            }
            if g.objs.len() == 0 {
                g.objs.push(Box::into_raw(Box::new(Obj {
                    unset: vec![],
                    bytes: vec![],
                    relocs: vec![],
                    align: 1,
                    cst: false,
                    own: NONE,
                    var: false,
                    val: false,
                })));
            }
            let root = g.modules.push(Module::default());
            *g.root.get_mut() = root;
            // Core is the first crate of all.
            if o.lib && o.name == "core" && base.is_none() {
                *g.core.get_mut() = (root, u32::MAX);
                g.names.get_mut().reserve(1);
                g.names.set(0, lex::s::CORE, 0, mkdef(d::MOD, root));
            }
            if inside() && base.is_some() && matches!(&o.name[..], "alloc" | "std") {
                g.names.get_mut().reserve(1);
                g.names.set(0, g.sym_of(&o.name, false), 0, mkdef(d::MOD, root));
            }
            // Macros of the crate say `$crate`; that is a name above all crates.
            let dollar = g.new_text(b"$crate");
            g.names.get_mut().reserve(64 + externs.len()); // also for the macros of `core`
            g.names.set(0, dollar, 0, mkdef(d::MOD, root));
            if o.lib && g.crates.iter().any(|c| (&c.name, &c.metadata) == (&o.name, &o.metadata)) {
                fail(
                    0,
                    format!(
                        "the current crate is indistinguishable from one of its dependencies: it has the same \
                        crate-name `{}` and was compiled with the same `-C metadata` arguments, so this will result \
                        in symbol conflicts between the two",
                        o.name
                    ),
                );
            }
            let mut cfgs = o.cfgs.clone();
            if !o.lib && g.unwind {
                if let Some(c) = g
                    .crates
                    .iter()
                    .rev()
                    .take_while(|c| c.name != "std")
                    .find(|c| c.has("panic=\"abort\""))
                {
                    fail(
                        0,
                        format!(
                            "the crate `{}` requires panic strategy `abort` which is incompatible with this \
                            crate's strategy of `unwind`",
                            c.name
                        ),
                    );
                }
            }
            if !trusted {
                cfgs.splice(
                    0..0,
                    target.cfgs(
                        o.asserts && !making,
                        !g.opt.has(opt::WRAP) && !making,
                        g.ub && !making,
                        g.unwind,
                        &o.features,
                    ),
                );
            }
            g.crates.get_mut().push(Crate {
                id: 0,
                name: o.name.clone(),
                metadata: o.metadata.clone(),
                edition: o.edition.clone(),
                cfgs: cfgs.iter().flat_map(|c| [c, "\0"]).collect::<String>().leak(),
                outer: o.outer,
                remap: o.remap.clone(),
                externs,
                root,
                dollar,
                tok: g.base.tok,
                xtok: g.base.xtok,
                libs: o.libs.clone(),
                procs: procs.iter().map(|p| (p.name.clone(), p.path.clone())).collect(),
                feats: 0,
                named: "",
                limit: 0,
            });
            if !making {
                let l = g
                    .crates
                    .iter()
                    .filter(|c| c.root != root && !g.in_lib(c.root) && c.has("ub_checks") != g.ub)
                    .map(|c| c.root)
                    .collect();
                g.old.get_mut().odd = l;
            }
            for (n, id) in &g.crates.last().unwrap().externs {
                let m = g.crates.iter().find(|c| c.id == *id).unwrap().root;
                g.names.set(root, EXT | g.sym_of(n, false), 0, mkdef(d::MOD, m));
            }
            g.names.get_mut().reserve(foreign.len());
            for (p, m) in procs.iter().zip(foreign) {
                // It takes the place of the one in `proc_macro`, which has no rules.
                if p.name == "<quote>" {
                    let q = mac::MACSYM | g.sym_of("quote", false);
                    if let Some(c) = g.crates.iter().find(|c| c.name == "proc_macro" && c.metadata == "std") {
                        let x = g.names.get(m, q).ty;
                        g.names.set(c.root, q, 0, x);
                    }
                    continue;
                }
                g.names.set(root, EXT | g.sym_of(&p.name, false), 0, mkdef(d::MOD, m));
            }
            *g.others.get_mut() =
                making || !g.only_std() || !g.crates.last().unwrap().externs.is_empty() || !procs.is_empty();
            *g.staged.get_mut() = if g
                .crates
                .iter()
                .any(|c| c.root >= g.old.modules && c.root != root && c.feats & mac::STAGED != 0)
            {
                root
            } else {
                g.old.modules
            };
            *g.e15.get_mut() = (o.edition == "2015", g.crates.iter().any(|c| c.edition == "2015"));
            if base.is_some() && g.core.0 != 0 {
                prelude_of(g, &o.edition);
            }
            if base.is_some() {
                *g.mac.log.get_mut() = vec![(g.base.tok, 0), (g.base.xtok, 0)];
            }
        })
    };
    mark!("setup");
    subt("setup");
    let r = guard(|| {
        load::load(
            g,
            rest,
            at,
            len,
            if base.is_none() && inside() {
                concat!(
                    include_str!("lib/intrins.rs"),
                    include_str!("lib/simd.rs"),
                    "#[cfg(not(target_family = \"wasm\"))] mod pers_ { use crate::{intrinsics_::imp::*, \
                        prelude::v1::*};\n",
                    include_str!("lib/pers.rs"),
                    "}\n"
                )
            } else {
                ""
            },
            &mut threads,
            more && !one,
        )
    });
    mark!("lex");
    subt("lex");
    let r = r.and_then(|r| r).and_then(|chunks| {
        guard(|| {
            subt("-");
            if g.syms.macs.load(Relaxed) {
                *g.side.get_mut() = unsafe { toks.add(lex::XMAX) };
                if g.lines {
                    *g.sources.get_mut() = util::reserve((lex::XMAX - X0 as usize) * 4) as *mut u32;
                }
                if !*g.mac.core {
                    let p = X0 as usize - mac::PTOKS;
                    let n = mac::lex_prelude(src.as_ptr(), load::MADE, unsafe { toks.add(p) }, &g.syms);
                    mac::prelude(g, p as u32, n as u32);
                }
            }
            *g.nsym.get_mut() = g.syms.count();
            collect::collect(g, chunks, threads);
            #[cfg(debug_assertions)]
            g.check_places();
            if g.core.0 == *g.root {
                lang_items(g);
                subt("lang items");
            } else if g.feat(mac::LANGI) {
                let l = g.lang.get_mut();
                for i in g.base.traits as usize..g.traits.len() {
                    let t = &g.traits[i];
                    if t.lang != 0 {
                        if l[t.lang as usize - 1] != 0 {
                            fail(t.tok, "found duplicate lang item");
                        }
                        l[t.lang as usize - 1] = i as u32;
                    }
                }
                for i in g.base.adts as usize..g.adts.len() {
                    let t = &g.adts[i];
                    if t.lang != 0 {
                        if l[t.lang as usize - 1] != 0 {
                            fail(t.tok, "found duplicate lang item");
                        }
                        l[t.lang as usize - 1] = i as u32;
                    }
                }
            } else if let Some(t) = (g.base.traits as usize..g.traits.len())
                .map(|i| &g.traits[i])
                .filter(|t| t.lang != 0)
                .map(|t| t.tok)
                .chain(
                    (g.base.adts as usize..g.adts.len())
                        .map(|i| &g.adts[i])
                        .filter(|a| a.lang != 0)
                        .map(|a| a.tok),
                )
                .next()
            {
                fail(t, "the attribute `lang` is for the library only");
            }
            // Files that macros name may have added some.
            *g.nsym.get_mut() = g.syms.count();
            *g.files.known.get_mut() = assets;
            g.assets();
            if !o.rlib.is_empty() {
                link::check_static_libs(g);
            }
            if !o.lib {
                *g.has_static.get_mut() = !link::native_libs(g, &|_| Some(String::new())).1.is_empty();
            }
            *g.nsym.get_mut() = g.syms.count();
            *g.dfn0.get_mut() = g.fns.len() as u32;
            *g.direct.get_mut() = if g.connect() { u32::MAX } else { g.base.fns };
            if !inside() && g.crates.iter().any(|c| c.name == "test" && c.metadata == "std") {
                test_named(g);
            }
            subt("imports");
        })
    });
    if r.is_err() && g.renamed() {
        return AGAIN;
    }
    if r.is_err() && named(g) {
        return MORE;
    }
    if let Err(e) = r {
        report(g, &e);
        return 1;
    }
    let nt: usize = g.files.cuts.iter().map(|c| c.n as usize).sum();
    let len: usize = g.files.cuts.iter().map(|c| c.e - c.s).sum();
    mark!("collect");
    let again = || DROPS.load(Relaxed) || !load::WANTED.lock().unwrap().is_empty();
    let r = guard(|| signatures(g, threads, o.lib));
    if lacking() {
        return MORE;
    }
    if again() {
        return AGAIN;
    }
    if let Err(e) = r {
        if superfluous(g, o, std::slice::from_ref(&e)) {
            return MORE;
        }
        report(g, &e);
        return 1;
    }
    lint::start(g, o.lib);
    *g.strict.get_mut() = mention::strict(g);
    mark!("sigs");
    if one {
        threads = wanted;
    }
    let mut lib: &mut [u8] = &mut [];
    if o.lib && (trusted || !(o.rlib.is_empty() && o.rmeta.is_empty())) {
        if let Err(e) = guard(|| {
            let files = g.files.list();
            // Those of the attributes too: on another image they are given with the text.
            let libs = link::own_libs(g);
            let c = g.crates.get_mut().last_mut().unwrap();
            c.id = crate_id(g, c, &libs, &files);
            if g.core.0 == *g.root || g.all_of_std() {
                names_that_drop(g);
            }
            if g.all_of_std() {
                flat_preludes(g);
            }
            if g.old.making {
                let errs = pre::make(g, threads, C::new(1 << 28, 1 << 20), |c, from| {
                    let (l, errs) = (Mutex::new(vec![(0, c)]), Mutex::new(vec![]));
                    l.lock().unwrap().extend((1..threads).map(|w| (w, C::new(1 << 28, 1 << 18))));
                    instances(g, &l, &g.pbatch, &AtomicUsize::new(from), false, &errs);
                    let mut l = l.into_inner().unwrap();
                    l.sort_unstable_by_key(|x| x.0);
                    let mut l = l.into_iter().map(|x| x.1);
                    let mut c = l.next().unwrap();
                    // All into one: an image has the code of one worker.
                    let by: Vec<[u32; 4]> = std::iter::once([0; 4]).chain(l.map(|x| c.absorb(x))).collect();
                    g.pbatch.set_len(g.insts.len());
                    for i in from..g.insts.len() {
                        let b = g.pbatch.at(i);
                        let [at, r, u, p] = by[b.worker as usize - g.old.parts.len()];
                        *b = link::Batch {
                            worker: g.old.parts.len() as u32,
                            start: b.start + at,
                            end: b.end + at,
                            first_reloc: b.first_reloc + r,
                            end_reloc: b.end_reloc + r,
                            first_frame: b.first_frame + u,
                            end_frame: b.end_frame + u,
                            first_site: b.first_site + p,
                            end_site: b.end_site + p,
                            ..*b
                        };
                    }
                    (c, errs.into_inner().unwrap())
                });
                if std::env::var_os("PRE").is_some() {
                    eprintln!("{} instances, {} not made:", g.insts.len(), errs.len());
                    for e in &errs {
                        report(g, e);
                    }
                }
            }
            lib = image::save(g, base.as_ref(), threads, trusted || o.repro, trusted);
            subt("image");
            if let (true, Some(b)) = (g.all_of_std(), &base) {
                lib = image::bundle(lib, b, threads);
            }
            // What opaque types are is forgotten: these bodies are read again.
            *g.reading.lock().unwrap() = Default::default();
            g.lates.lock().unwrap().clear();
        }) {
            report(g, &e);
            return 1;
        }
        mark!("image");
        // Upstream has checked its bodies, and what cannot be compiled is told where it is used. `PRE=1` checks them.
        if inside() && std::env::var_os("PRE").is_none() && !o.rlib.is_empty() {
            return match image::write(&o.rlib, lib, false) {
                Ok(()) => 0,
                Err(e) => {
                    opts::error(&format!("cannot write `{}`: {e}", o.rlib), "");
                    1
                }
            };
        }
        if trusted {
            let r = image::write(&o.rlib, lib, false).is_err();
            subt("image written");
            return r as i32;
        }
    }
    // Without a program to write, bodies are only checked.
    let check = o.bin.is_empty();
    // Bodies: parse, check, lower and generate code, one function at a time, batches in parallel.
    let nf = g.fns.len().min(*g.dfn0 as usize);
    let mut batches: Vec<link::Batch> = vec![];
    {
        let f = g.base.fns as usize;
        let (mut f0, mut cost) = (f, 0);
        for f in f..nf {
            let b = g.fns[f].body;
            if b != 0 {
                cost += 40 + (g.tok(b) >> 6);
            }
            if cost > 6000 || f + 1 == nf || b != 0 && g.layout.is_some() {
                batches.push(link::Batch { first_fn: f0 as u32, end_fn: f as u32 + 1, ..Default::default() });
                f0 = f + 1;
                cost = 0;
            }
        }
    }
    let fnpos: VArr<FnPlace> = VArr::new(nf + 1);
    fnpos.set_len(nf);
    let done: VArr<link::Batch> = VArr::new(batches.len() + 1);
    done.set_len(batches.len());
    let next = AtomicUsize::new(0);
    let (cut, next_cut) = (g.cut_items(), AtomicUsize::new(0));
    let formed = fx::formed::Items::new();
    let errs: Mutex<Vec<CompileError>> = Mutex::new(vec![]);
    // What `type A = impl Tr` is must be known before a type with it in a field is used.
    let defs: Vec<u32> = if g.aliased.load(Relaxed) {
        (g.base.fns..g.fns.len() as u32)
            .filter(|f| fx::opaque::defines(g, *f))
            .collect()
    } else {
        vec![]
    };
    if g.aliased.load(Relaxed) {
        let mut fx = fx::Fx::new(g);
        for &f in &defs {
            if let Err(mut e) = own_body(g, f, &mut fx) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
                fx = fx.anew();
            } else if g.fns[f as usize].np == 0 {
                fnpos.set(f as usize, FnPlace::instance(g.instance(f, g.intern_tuple(&[]), 0)));
            }
        }
        if errs.lock().unwrap().is_empty() {
            if let Err(mut e) = guard(|| {
                g.undefined();
                fx::opaque::check(g, &mut fx);
                reveal_impls(g);
            }) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
            }
        }
        for t in g.later.lock().unwrap().iter().filter(|t| g.adt(**t).is_some_and(|a| a.np == 0)) {
            if let Err(mut e) = guard(|| g.layout(*t)) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
            }
        }
    }
    if !g.dumps.lock().unwrap().is_empty() && errs.lock().unwrap().is_empty() {
        errs.lock().unwrap().extend(dump::layouts(g).into_iter().map(|mut e| {
            g.blame(&mut e);
            e
        }));
    }
    let cgs: Mutex<Vec<(usize, C)>> = Mutex::new(vec![]);
    let (next1, ready) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let seen = seen(g);
    g.seen.store(seen, Relaxed);
    let idle = if check || o.routines {
        vec![]
    } else {
        uncalled::find(g, nf as u32)
    };
    let idle = |f: u32| idle.get((f - g.base.fns) as usize).is_some_and(|x| *x);
    subt("fns that nobody calls");
    // Threads that have nothing to do while a single batch is compiled.
    let spare = if batches.len() != 1 {
        0
    } else if more {
        8
    } else {
        threads
    };
    par(threads.min(batches.len()), |w| {
        let mut fx = fx::Fx::new(g);
        let mut inl = (g.opt.has(opt::INLINE) && !check).then(|| inline::Inl::new(g));
        let mut c = C::new(nt * 64 + (1 << 28), len / 5 / threads);
        // What may be taken in is read before the others.
        if g.short != 0 {
            loop {
                let i = next1.fetch_add(1, Relaxed);
                if i >= batches.len() {
                    break;
                }
                for f in batches[i].first_fn..batches[i].end_fn {
                    let x = &g.fns[f as usize];
                    if x.body == 0 || x.np == 0 && !g.is_short(f) || x.opaques != 0 {
                        continue;
                    }
                    match guard(|| {
                        fx.func(f as usize);
                        fx.publish();
                    }) {
                        Ok(()) => g.gbodies.set(f as usize, fx.b.keep(g)),
                        Err(mut e) => {
                            if e.tok == 0 {
                                e.tok = fx.lost(f);
                            }
                            g.blame(&mut e);
                            errs.lock().unwrap().push(e);
                            fx = fx.anew();
                        }
                    }
                    // Whoever refers to it names the instance itself, see `G::dep_fn`: nobody asks for this number.
                    fnpos.set(f as usize, FnPlace::instance(0));
                }
                ready.fetch_add(1, Release);
            }
            while ready.load(Acquire) < batches.len() {
                std::thread::yield_now();
            }
            if !errs.lock().unwrap().is_empty() {
                inl = None;
            }
        }
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= batches.len() {
                break;
            }
            let mut b = batches[i];
            c.begin();
            b.worker = (w + g.old.parts.len()) as u32;
            b.begin(&c);
            for f in b.first_fn..b.end_fn {
                if g.fns[f as usize].body == 0 || defs.contains(&f) {
                    continue;
                }
                if check {
                    if let Err(mut e) = guard(|| {
                        fx.func(f as usize);
                        fx.publish();
                    }) {
                        if e.tok == 0 {
                            e.tok = fx.lost(f);
                        }
                        g.blame(&mut e);
                        errs.lock().unwrap().push(e);
                        fx = fx.anew();
                    }
                    continue;
                }
                if g.short != 0 && g.fns[f as usize].np != 0 && g.fns[f as usize].opaques == 0 || g.is_short(f) {
                    continue;
                }
                if g.fns[f as usize].opaques != 0 {
                    match own_body(g, f, &mut fx) {
                        Ok(()) => {
                            if g.fns[f as usize].np == 0 {
                                let place = if idle(f) {
                                    FnPlace::UNMADE
                                } else {
                                    FnPlace::instance(g.instance(f, g.intern_tuple(&[]), 0))
                                };
                                fnpos.set(f as usize, place);
                            }
                        }
                        Err(mut e) => {
                            g.blame(&mut e);
                            errs.lock().unwrap().push(e);
                            fx = fx.anew();
                        }
                    }
                    continue;
                }
                if g.fns[f as usize].np != 0 || idle(f) {
                    // Generic: check once, keep the IR; instances are generated later. So too one that nobody calls.
                    if g.fns[f as usize].np == 0 {
                        fnpos.set(f as usize, FnPlace::UNMADE);
                    }
                    match guard(|| {
                        fx.func(f as usize);
                        fx.publish();
                        if g.fns[f as usize].np == 0 {
                            mention::values(g, &fx.b.ir());
                        }
                    }) {
                        Ok(()) => g.gbodies.set(f as usize, fx.b.keep(g)),
                        Err(mut e) => {
                            if e.tok == 0 {
                                e.tok = fx.lost(f);
                            }
                            g.blame(&mut e);
                            errs.lock().unwrap().push(e);
                            fx = fx.anew();
                        }
                    }
                    continue;
                }
                let r = guard(|| {
                    fx.func(f as usize);
                    // With opaque types it is compiled after all bodies are checked, as an instance.
                    if fx.opqs {
                        fx.publish();
                        g.gbodies.set(f as usize, fx.b.keep(g));
                        g.lates.lock().unwrap().push(f);
                        return FnPlace::instance(g.instance(f, g.intern_tuple(&[]), 0));
                    }
                    if fx.b.deadb {
                        mention::note(g, &fx.b.ir());
                    }
                    fx.p = 0;
                    if *DUMP {
                        fx.b.ir().dump(g, g.name(g.fns[f as usize].name));
                    }
                    c.depth(0);
                    if let Some(x) = inl.as_ref().filter(|_| spare > 1 && fx.b.gcalls.len() >= 32) {
                        let l = glob::showing(seen, || x.wishes(&fx.b.ir()));
                        if l.len() >= 32 {
                            let next = AtomicUsize::new(0);
                            par(spare.min(l.len() / 8), |_| {
                                let mut x = inline::Inl::new(g);
                                loop {
                                    let i = next.fetch_add(1, Relaxed);
                                    if i >= l.len() {
                                        break;
                                    }
                                    let _ = guard(|| glob::showing(seen, || x.ahead_of(l[i].0, l[i].1)));
                                }
                            });
                        }
                    }
                    let better = match guard(|| {
                        inl.as_mut().and_then(|x| glob::showing(seen, || x.top(f as u32, &fx.b.ir())))
                    }) {
                        // What it calls has a constant without a value: that is for the instance to say.
                        Err(_) if ceval::ran() && *g.main != u32::MAX && !g.old.making => {
                            inl = None;
                            None
                        }
                        r => r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e))),
                    };
                    if *DUMP {
                        if let Some(k) = &better {
                            k.dump(g, "better");
                        }
                    }
                    FnPlace::in_batch(i as u32, c.func(g, &better.unwrap_or(fx.b.ir()), f == *g.main).0)
                });
                match r {
                    Ok(q) => fnpos.set(f as usize, q),
                    Err(mut e) => {
                        if e.tok == 0 {
                            e.tok = fx.lost(f);
                        }
                        g.blame(&mut e);
                        errs.lock().unwrap().push(e);
                        fx = fx.anew();
                    }
                }
            }
            b.finish(&c);
            done.set(i, b);
        }
        while let Some(x) = cut.get(next_cut.fetch_add(1, Relaxed)) {
            if let Err(mut e) = guard(|| g.check_cut(*x)) {
                g.blame(&mut e);
                errs.lock().unwrap().push(e);
            }
        }
        if g.bck != 0 && errs.lock().unwrap().is_empty() {
            formed.check(g, &mut fx);
        }
        cgs.lock().unwrap().push((w, c));
    });
    subt("batches");
    // What a C library may ask for of other crates.
    if !check && errs.lock().unwrap().is_empty() {
        if let Err(e) = guard(|| {
            link::sections(g).iter().for_each(|x| {
                for c in &x.members {
                    ceval::need(g, *c as usize);
                }
            })
        }) {
            errs.lock().unwrap().push(e);
        }
    }
    if *g.has_static && !check && errs.lock().unwrap().is_empty() {
        if let Err(e) = guard(|| {
            for f in g.far_exports() {
                if f & attr::OWN != 0 {
                    ceval::need(g, (f & !attr::OWN) as usize);
                } else {
                    fnpos.set(f as usize, FnPlace::instance(g.instance(f, t::UNIT, 0)));
                    g.lates.lock().unwrap().push(f);
                }
            }
        }) {
            errs.lock().unwrap().push(e);
        }
    }
    if let Err(mut e) = guard(|| {
        attrform::doc_macros(g);
        attrform::forbids(g)
    }) {
        g.blame(&mut e);
        errs.lock().unwrap().push(e);
    }
    if let Err(mut e) = guard(|| life::bodies(g)) {
        g.blame(&mut e);
        errs.lock().unwrap().push(e);
    }
    if g.bck != 0 && errs.lock().unwrap().is_empty() {
        errs.lock().unwrap().extend(formed.errors().into_iter().map(|mut e| {
            g.blame(&mut e);
            e
        }));
    }
    {
        let mut errs = errs.lock().unwrap();
        if errs.is_empty() {
            errs.append(&mut g.lasts.lock().unwrap());
        }
    }
    // Last, so that a file that has other errors tells them.
    if *g.main == u32::MAX
        && !o.lib
        && !o.cdylib
        && !(g.feat(mac::NOMAIN) && g.target.arch == target::Arch::Wasm32)
        && errs.lock().unwrap().is_empty()
    {
        let _ = guard(|| {
            foreign_main(g);
            fail(
                end_of_root(g),
                if g.modules[*g.root as usize].globs != 0 && g.clash(*g.root, lex::s::MAIN, 1) {
                    "`main` is ambiguous"
                } else if g.feat(mac::NOMAIN) {
                    no_main(g)
                } else {
                    "`main` function not found in crate"
                },
            )
        })
        .map_err(|mut e| {
            if e.msg.contains("not found") {
                at_end_of_root(g, &mut e);
            }
            errs.lock().unwrap().push(e);
        });
    }
    if errs.lock().unwrap().is_empty() && g.atys.len() > g.base.atys as usize {
        if let Err(mut e) = guard(|| g.endless()) {
            g.blame(&mut e);
            errs.lock().unwrap().push(e);
        }
    }
    show(true);
    if errs.lock().unwrap().is_empty() {
        if let Err(mut e) = guard(|| g.leaked()) {
            g.blame(&mut e);
            errs.lock().unwrap().push(e);
        }
    }
    let ibatch = &g.pbatch;
    let first = AtomicUsize::new(g.base.insts as usize);
    if errs.lock().unwrap().is_empty() && g.insts.len() > g.base.insts as usize && !check {
        // Little of the program may be its own, and much be found behind it.
        let all = if base.is_none() {
            1
        } else if more {
            8
        } else {
            threads
        };
        let few = cgs.lock().unwrap().len() < all;
        if instances(g, &cgs, ibatch, &first, few, &errs) {
            {
                let mut l = cgs.lock().unwrap();
                for w in l.len()..all {
                    l.push((w, C::new(nt * 64 + (1 << 28), 1 << 16)));
                }
            }
            instances(g, &cgs, ibatch, &first, false, &errs);
        }
    }
    if *g.strict && !check && errs.lock().unwrap().is_empty() {
        errs.lock().unwrap().extend(mention::walk(g, o.lib || o.cdylib));
    }
    subt("instances");
    if lacking() {
        return MORE;
    }
    if again() || lint::late(g) {
        return AGAIN;
    }
    let mut warnings = vec![];
    if errs.lock().unwrap().is_empty() {
        for (e, hard) in lint::finish(g) {
            if hard {
                errs.lock().unwrap().push(e);
            } else {
                warnings.push(e);
            }
        }
    }
    let failed = |errs: &Mutex<Vec<CompileError>>| {
        let mut errs = std::mem::take(&mut *errs.lock().unwrap());
        errs.sort_by_cached_key(|e| (g.order(e.tok), e.msg.clone()));
        errs.dedup_by(|a, b| a.tok == b.tok && a.msg == b.msg && a.at.is_none() && b.at.is_none());
        for e in errs.iter().take(200) {
            report(g, e);
        }
        !errs.is_empty()
    };
    if !errs.lock().unwrap().is_empty() && superfluous(g, o, &errs.lock().unwrap()) {
        return MORE;
    }
    let bad = failed(&errs);
    for e in &warnings {
        tell(g, "warning", e);
    }
    if bad {
        return 1;
    }
    if check {
        mark!("bodies");
        let r = outputs(g, o, lib, &[]);
        mark!("write");
        if time {
            let _ = last;
            eprintln!(
                "{} | total {:.2} ms | {nt} tokens, {} types | {threads} threads",
                times(&marks),
                t0.elapsed().as_secs_f64() * 1e3,
                g.tys.len()
            );
        }
        return r;
    }
    let mut cgs = cgs.into_inner().unwrap();
    cgs.sort_by_key(|c| c.0);
    // Never dropped: what is from an image cannot be.
    let mut cgs = std::mem::ManuallyDrop::new(cgs.into_iter().map(|c| c.1).collect::<Vec<C>>());
    cgs.splice(0..0, g.old.parts.iter().map(|p| C::old(&p.raw)));
    mark!("bodies");
    if o.routines {
        print_routines(g, &cgs, done.slice(0, batches.len()), &fnpos);
        return 0;
    }
    let order = loop {
        let mut miss = vec![];
        let o = match guard(|| link::order(g, &cgs, done.slice(0, batches.len()), &fnpos, ibatch.raw(), &mut miss)) {
            Ok(x) => x,
            Err(e) => {
                report(g, &e);
                return 1;
            }
        };
        subt("order");
        if miss.is_empty() {
            break o;
        }
        subt("made late");
        // Only code and objects of an image have named these instances, whose own code does not do.
        miss.sort_unstable();
        for i in miss {
            if i < g.base.insts {
                g.again(i, 0);
            }
        }
        let l = Mutex::new(vec![(cgs.len() - 1 - g.old.parts.len(), cgs.pop().unwrap())]);
        instances(g, &l, ibatch, &first, false, &errs);
        if failed(&errs) {
            return 1;
        }
        cgs.push(l.into_inner().unwrap().pop().unwrap().1);
    };
    let unsure = std::mem::take(&mut *g.unsure.lock().unwrap());
    if !unsure.is_empty() {
        let l: Vec<u32> = unsure.iter().map(|x| x.0).collect();
        if let Some(i) = link::first_reached(g, &cgs, &order, &fnpos, &l) {
            report(g, &unsure.iter().find(|x| x.0 == i).unwrap().1);
            return 1;
        }
        if let Some(e) = mention::main(g) {
            report(g, &e);
            return 1;
        }
    }
    if o.map {
        link::show_all(g, &cgs, &order, &fnpos, batches.len());
    }
    // How much there is to link shows only now: the program itself may be small, and what it uses of other crates
    // large. Waking them takes a tenth of a millisecond or two, for which there must be tables to write (`-g`) or much
    // code.
    let threads = if more && order.batches.len() >= if g.lines { 256 } else { 4096 } {
        threads.max(8)
    } else {
        threads
    };
    let (p, n) = match guard(|| C::link(g, &cgs, done.slice(0, batches.len()), &fnpos, order, threads)) {
        Ok(x) => x,
        Err(e) => {
            report(g, &e);
            return 1;
        }
    };
    mark!("link");
    if o.map {
        let mut at = 0x1_0000_0400u64;
        for b in done.slice(0, batches.len()) {
            for f in b.first_fn..b.end_fn {
                if g.fns[f as usize].body == 0 {
                    continue;
                }
                if let Some((_, place)) = fnpos[f as usize].batch() {
                    println!("{:x} {}", at + (place - b.start) as u64, g.name(g.fns[f as usize].name));
                }
            }
            at += (b.end - b.start) as u64;
        }
    }
    let img = unsafe { std::slice::from_raw_parts(p, n) };
    if outputs(g, o, lib, img) != 0 {
        return 1;
    }
    mark!("write");
    if time {
        subt(&format!("{} sets of tables,", fx::MADE.load(Relaxed)));
        let _ = last;
        let total = t0.elapsed().as_secs_f64() * 1e3;
        let lines: usize = g
            .files
            .cuts
            .iter()
            .map(|c| g.src[c.s..c.e].iter().filter(|c| **c == b'\n').count())
            .sum();
        let st = cgs.iter().fold((0, 0, 0, 0, 0), |a, c| {
            (
                a.0 + c.stats().insts,
                a.1 + c.stats().bytes,
                a.2 + c.stats().spills,
                a.3 + c.stats().locals,
                a.4 + c.stats().reglocals,
            )
        });
        eprintln!(
            "{} | total {total:.2} ms | {:.2} Mlines/s, {lines} lines, {nt} tokens, {nf} fns, {} types | ir {} \
            code {} B out {n} B | {threads} threads | spills {} reg {}/{}",
            times(&marks),
            lines as f64 / total / 1e3,
            g.tys.len(),
            st.0,
            st.1,
            st.2,
            st.4,
            st.3
        );
    }
    0
}

fn times(marks: &[(&str, f64)]) -> String {
    marks
        .iter()
        .map(|m| format!("{} {:.2}", m.0, m.1))
        .collect::<Vec<_>>()
        .join("  ")
}

/// Writes all files that were asked for. Removes a file. While it is open its memory stays, and to give that back takes
/// a third of the time that writing takes: a thread does it meanwhile, if the new file has `n` bytes and that is much.
fn remove(path: &str, n: usize) {
    let old = if cfg!(target_os = "linux") && n > 1 << 20 {
        std::fs::File::open(path).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(path);
    if let Some(f) = old {
        util::aside(move || drop(f));
    }
}

fn outputs(g: &G, o: &opts::Opts, lib: &mut [u8], bin: &[u8]) -> i32 {
    use std::os::unix::fs::OpenOptionsExt;
    let one = |f: &str, what: &str, r: std::io::Result<()>| match r {
        Ok(()) => {
            opts::wrote(f, what);
            true
        }
        Err(e) => {
            opts::error(&format!("cannot write `{f}`: {e}"), "");
            false
        }
    };
    if !o.dep.is_empty() {
        if let Err(e) = std::fs::write(&o.dep, load::dep_info(g, &o.about)) {
            opts::error(&format!("error writing dependencies to `{}`: {e}", o.dep), "");
            return 1;
        }
        opts::wrote(&o.dep, "dep-info");
    }
    if !o.dir.is_empty() && std::fs::create_dir_all(&o.dir).is_err() {
        opts::error("failed to find or create the directory specified by `--out-dir`", "");
        return 1;
    }
    // `autocfg`, with which build scripts try what the compiler can, asks for this, only to see whether it fails.
    if !o.ll.is_empty()
        && !one(&o.ll, "llvm-ir", std::fs::write(&o.ll, "; derust does not use LLVM and has no such code.\n"))
    {
        return 1;
    }
    // An image of the library has its time in it all the same: else each program would read all of it.
    let plain = o.repro && !inside();
    if !o.rmeta.is_empty()
        && !one(
            &o.rmeta,
            "metadata",
            if o.lib {
                image::write(&o.rmeta, lib, plain)
            } else {
                std::fs::write(&o.rmeta, "")
            },
        )
    {
        return 1;
    }
    if !o.rlib.is_empty() {
        // Both files are the same.
        if !image::special(&o.rlib) {
            let _ = std::fs::remove_file(&o.rlib);
        }
        if !one(
            &o.rlib,
            "link",
            if o.rmeta.is_empty() || image::special(&o.rlib) || std::fs::hard_link(&o.rmeta, &o.rlib).is_err() {
                image::write(&o.rlib, lib, plain)
            } else {
                Ok(())
            },
        ) {
            return 1;
        }
    }
    if !o.bin.is_empty() {
        let dev = image::special(&o.bin);
        if !dev {
            remove(&o.bin, bin.len());
        }
        if !one(
            &o.bin,
            "link",
            if dev {
                std::fs::write(&o.bin, bin)
            } else {
                std::fs::OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .mode(0o755)
                    .open(&o.bin)
                    .and_then(|mut f| util::write_all(&mut f, bin))
            },
        ) {
            return 1;
        }
    }
    0
}
