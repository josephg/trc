//! The tables of a crate, empty but for the names that have fixed numbers.
use super::Plan;
use crate::{
    column::{ByType, Column},
    crowd,
    drive::Job,
    explaining::Explaining,
    glob::*,
    image, lex, lint,
    load::{self, X0},
    mac, madetext, memory, opt, pre, project, shared,
    util::*,
};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
use std::sync::Mutex;

impl Job<'_> {
    /// What all crates of a project have in common: that of the library, or for that itself the first one.
    fn shared<T: Default>(&self, of: impl FnOnce(&G) -> shared::One<T>) -> shared::One<T> {
        self.prev.as_deref().map_or_else(shared::One::default, of)
    }
}

/// A table with room for `cap` rows. In a project only the first crate has it: `project::tables` gives others that one.
fn fresh<T: crate::zeroed::Zeroed, K>(job: &Job, cap: usize) -> VArr<T, K> {
    VArr::new(if job.prev.is_some() { 1 } else { cap })
}

/// The tables of the crate, all of them empty.
pub(super) fn globals(job: &Job, plan: &Plan, src: memory::Stretch, len: usize, at: image::Free) -> G {
    let (o, target) = (job.o, job.o.target);
    // Typically 0.53 bytes of tokens per byte of source. Behind those of the root file is room for other files, the
    // macros of `core` and expansions.
    let (own, room) = (len * 4, (2 * lex::XMAX - len + (load::MADE + madetext::TEXT >> 6)) * 4);
    let toks = if let Some(old) = job.prev.as_deref() {
        old.toks
    } else {
        // `own` and `room` together.
        let n = 2 * lex::XMAX + (load::MADE + madetext::TEXT >> 6);
        let p = memory::reserve_more(at.toks * 4, own, len / 2, room);
        Words::over(&memory::all(p)[..n])
    };
    let nsym = job.base.as_ref().map_or(0, |b| b.nsym());
    // a token has at least a byte; macros make more than there is in the source
    let cap = (at.text + len + nsym + (1 << 24)).max(if project::on() { shared::ITEMS } else { 0 });
    let (pw, pk) = (1u32 << target.lg, 8 | target.lg);
    static GS: AtomicUsize = AtomicUsize::new(1);
    let mut g = G {
        id: GS.fetch_add(1, Relaxed),
        win: job.win,
        sees: Phase::new(if job.win.no == 0 {
            Default::default()
        } else {
            job.sees.clone()
        }),
        below: job.below.clone(),
        ground: job.prev.clone(),
        left: Default::default(),
        doors: Default::default(),
        core_tally: Default::default(),
        all_declared: Default::default(),
        lists: (project::on() && job.prev.is_none()).then(project::lists),
        env: job.env,
        orders: o.given.clone(),
        only_lib: job.only_lib,
        codes: SetOnce::new(job.shared(|g| *g.codes)),
        made: SetOnce::new(shared::Stages::over(fresh(job, if project::on() { 1 << 26 } else { 1 }))),
        calls: SetOnce::new(fresh(job, if project::on() { 1 << 30 } else { 1 })),
        objcode: fresh(job, if project::on() { 1 << 24 } else { 1 }),
        connected: Default::default(),
        changed_objs: Default::default(),
        taken: SetOnce::new(job.shared(|g| *g.taken)),
        lined: Default::default(),
        located: job.shared(|g| g.located),
        own_cells: Default::default(),
        late_drops: false.into(),
        allocs: Default::default(),
        pbatch: SetOnce::new(fresh(job, 1 << 26)),
        firsts: Default::default(),
        same_names: Default::default(),
        named_crates: Default::default(),
        old: Phase::new(pre::Old::default()),
        libopt: o.libopt,
        ub: if plan.making { !o.bare } else { o.asserts && !o.routines },
        opt: if plan.making {
            opt::Opt { on: o.opt.on & !opt::WRAP | if o.bare { opt::WRAP } else { 0 }, ..o.opt }
        } else {
            o.opt
        },
        short: if o.opt.has(opt::INLINE) && !o.bin.is_empty() {
            8 * o.opt.limit
        } else {
            0
        },
        done: SetOnce::new(job.shared(|g| *g.done)),
        nakeds: Default::default(),
        gathered: Default::default(),
        gathers: Default::default(),
        gats: Default::default(),
        no_fns: Default::default(),
        target,
        features: o.features.clone(),
        isa: crate::features::isa(target.arch, &o.features),
        pw,
        pk,
        src: crate::atoms::Text::over(src),
        toks,
        syms: Phase::new(lex::Syms::new(len, nsym)),
        path: o.input.clone(),
        files: load::Files::new(at, len),
        vispaths: Default::default(),
        lifes: Default::default(),
        lifeq: Default::default(),
        exports: Default::default(),
        libs: Default::default(),
        others: Told::new(true),
        staged: Told::new(ModId::TOP),
        has_static: Told::new(false),
        wrong: Default::default(),
        broken: Default::default(),
        spoiled: Default::default(),
        lasts: Default::default(),
        bigs: Default::default(),
        galloc: Default::default(),
        own_allocs: Default::default(),
        customs: Default::default(),
        std: Default::default(),
        unseen: SetOnce::new(Unseen { name: false, alloc: None, std: None }),
        definers: Default::default(),
        aliased: Default::default(),
        kdefs: Default::default(),
        uses: Default::default(),
        oimpls: Default::default(),
        reveals: Default::default(),
        dumps: Default::default(),
        asm_statics: job.shared(|g| g.asm_statics),
        entries: Default::default(),
        forced: Default::default(),
        reading: job.shared(|g| g.reading),
        marks: Default::default(),
        later: Default::default(),
        bare: Default::default(),
        owned: Default::default(),
        ctors: Default::default(),
        tys: job.prev.as_deref().map_or_else(ByType::new, |old| old.tys.shared()),
        strict: Told::new(false),
        said: Default::default(),
        unsure: job.shared(|g| g.unsure),
        cmarks: Default::default(),
        stabs: Default::default(),
        lintat: Default::default(),
        docmacs: Default::default(),
        lint: Phase::new(lint::Lints::of(job.win.no, &o.given.lints)),
        lay: job.prev.as_deref().map_or_else(ByType::new, |old| old.lay.shared()),
        terms: job.prev.as_deref().map_or_else(derust_traits::term::Global::new, |old| old.terms.shared()),
        tylist: fresh(job, cap * 2),
        tymap: job.shared(|g| g.tymap),
        natures: job.prev.as_deref().map_or_else(ByType::new, |old| old.natures.shared()),
        found: job.prev.as_deref().map_or_else(ByType::new, |old| old.found.shared()),
        offs: fresh(job, 1 << 26),
        states: fresh(job, 1 << 26),
        shapes: fresh(job, 1 << 24),
        dynuse: Default::default(),
        dynb: ByType::lent(),
        shapemap: job.shared(|g| g.shapemap),
        vtabs: job.shared(|g| g.vtabs),
        lxi: job.prev.as_deref().map_or_else(ByType::new, |old| old.lxi.shared()),
        lxs: fresh(job, LOCAL as usize),
        insts: fresh(job, 1 << 26),
        instmap: job.shared(|g| g.instmap),
        gbodies: fresh(job, cap),
        wclos: job.shared(|g| g.wclos),
        first_clos: job.shared(|g| g.first_clos),
        wbodies: job.shared(|g| g.wbodies),
        arena: if job.prev.is_some() {
            VArr::new(1)
        } else if plan.threads > 2 || plan.free {
            // Many threads fill it, or may later, each a part of its own: with huge pages the system clears 2 MB for
            // each, and looks for a place for them, which took 2 s in place of 0.5 where memory was in pieces.
            VArr::new(1 << 31)
        } else {
            VArr::large(1 << 31)
        },
        clos: fresh(job, cap),
        leaks: Default::default(),
        wheres: Default::default(),
        binders: Default::default(),
        flats: Default::default(),
        aldyns: Default::default(),
        procmac: Told::new(o.procmac),
        testing: Told::new(o.test),
        tests: Default::default(),
        lates: Mutex::new(vec![]),
        put_off: Mutex::new(vec![]),
        seen: Default::default(),
        fnobjs: job.shared(|g| g.fnobjs),
        modules: fresh(job, cap),
        globs: fresh(job, cap),
        fields: fresh(job, cap),
        adts: fresh(job, cap),
        variants: fresh(job, cap),
        fns: fresh(job, cap),
        consts: fresh(job, cap),
        aliases: fresh(job, cap),
        imports: VArr::lent(cap),
        steps: VArr::lent(cap),
        impls: VArr::lent(cap),
        lib_impls: fresh(job, cap),
        assoc: VArr::lent(cap),
        names: Phase::new(Names::new()),
        patsym: fresh(job, cap),
        odds: Default::default(),
        selfj: Default::default(),
        headers: Default::default(),
        cands: fresh(job, cap),
        inners: Column::new(LOCAL as usize),
        traits: fresh(job, cap),
        bounds: fresh(job, cap * 4),
        timpls: fresh(job, cap),
        impl_links: fresh(job, cap),
        iitems: fresh(job, cap * 4),
        type_at: fresh(job, cap),
        tsym: fresh(job, cap),
        titems: fresh(job, cap),
        item_links: fresh(job, cap),
        crowds: crowd::Crowds::new(o.crowds),
        watched: std::env::var_os("DERUST_STRICT").is_some_and(|x| !x.is_empty()),
        body_order: o.body_order,
        core_tells: o.core,
        layout: o.layout,
        atys: fresh(job, cap),
        ready: Told::new(0),
        sigs: Told::new(false),
        opaques_made: Told::new(false),
        has_unnamed: Told::new(false),
        core: Default::default(),
        prel: Default::default(),
        prelc: Default::default(),
        prels: Default::default(),
        intrm: Told::new(None),
        lang: std::array::from_fn(|_| Told::new(0)),
        dfn0: Told::new(FnId::at(u32::MAX)),
        adtb: Told::new(false),
        wfs: false.into(),
        kinsts: fresh(job, 1 << 24),
        kmap: job.shared(|g| g.kmap),
        declared: Default::default(),
        cells: job.shared(|g| g.cells),
        halt: false.into(),
        cbodies: job.shared(|g| g.cbodies),
        cnums: job.shared(|g| g.cnums),
        kbodies: fresh(job, cap),
        sels: VArr::lent(1 << 26),
        selmap: Default::default(),
        dr: Told::new(false),
        growing: Told::new(false),
        alloc: Default::default(),
        mayd: Told::new(job.drops),
        noisy: Default::default(),
        packed: Default::default(),
        unions: Default::default(),
        dflts: Default::default(),
        hc: Told::new(false),
        stands: SetOnce::new(vec![]),
        nds: Column::new(LOCAL as usize),
        dtarget: [ByType::lent(), ByType::lent()],
        objs: fresh(job, 1 << 24),
        objlock: job.shared(|g| g.objlock),
        strs: job.shared(|g| g.strs),
        main: Told::new(None),
        start: Told::new(None),
        nstr0: Told::new(0),
        nstr1: Told::new(0),
        tails: Column::new(LOCAL as usize),
        nsym: Told::new(0),
        side: Default::default(),
        sources: Default::default(),
        told: Default::default(),
        bodies: Default::default(),
        ready_lines: Default::default(),
        mac: Box::new(mac::Shared::new(
            load::MADE + mac::PRELUDE.len() + 128,
            if job.prev.is_some() { 1 } else { cap },
        )),
        cfg: Default::default(),
        root: Told::new(ModId::TOP),
        base: Default::default(),
        direct: Told::new(FCLONE),
        loud: o.loud,
        codeless: o.bin.is_empty() && o.rlib.is_empty() && o.ll.is_empty(),
        symbols: o.symbols,
        lines: o.lines || plan.making && target.unwinds(),
        debug: job.debug.unwrap_or(o.lines || plan.making && target.unwinds()),
        unwind: o.unwind || plan.making && target.unwinds(),
        unwinds: o.target.unwinds(),
        aborts: o.aborts,
        unwind_fns: [const { AtomicU32::new(NONE) }; 4],
        rt: o.routines,
        report: NONE.into(),
        lax: Default::default(),
        paths: job.shared(|g| g.paths),
        recs: job.shared(|g| g.recs),
        crates: Phase::new(vec![]),
        has_externs: Told::new(false),
        e15: SetOnce::new((false, false)),
        given: job.given.clone(),
        explaining: Explaining::default(),
    };
    if let Some(old) = job.prev.as_deref() {
        project::tables(old, &mut g);
    }
    g
}

/// The symbols that are there before the text is read.
pub(super) fn symbols(g: &G, job: &Job) {
    let o = job.o;
    g.syms.get_mut().text_at(g.mac.text, g.src, o.edition.as_str() >= "2021");
    g.syms.get_mut().e15 = o.edition == "2015";
    g.syms.get_mut().e24 = o.edition == "2024";
    // They lie behind the tokens and their `side` words.
    g.syms.get_mut().blocks = g.toks.behind(2 * lex::XMAX).atoms();
    if g.lines && job.prev.is_none() {
        g.syms.get_mut().places = (g.toks.address(), memory::rows(X0 as usize));
    }
    if let Some(old) = job.prev.as_deref() {
        // All write where the tokens of their own text and expansions are.
        g.sources.tell(*old.sources);
        return project::symbols(old, g);
    }
    // Before any name is seen: these have fixed numbers.
    match &job.base {
        Some(b) => b
            .load_syms(g)
            .unwrap_or_else(|e| fail(0, format!("cannot read `{}`: {e}", b.path))),
        None => g.syms.known(),
    }
}
