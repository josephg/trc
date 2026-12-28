//! Compiles one crate, from its text to the files that were asked for.
use crate::{
    bodies::Bodies,
    cg::{self, Gen},
    collect,
    column::ByType,
    column::Column,
    crowd,
    decls::signatures,
    drive::{changed_by_unnamed, lacking, named, superfluous, test_named, Job, Stop, DROPS},
    fx,
    glob::*,
    image::{self, Crate},
    inside,
    instances::instances,
    lenient::{self, Lenient},
    lex,
    link::{self, FnPlace},
    lint,
    load::{self, X0},
    mac, madetext, memory, mention, opt, opts, par, pm, pre, prelude_of, project, realstd,
    report::{report, tell, told, Errors},
    routines, shared,
    stdnames::{flat_preludes, lang_items, names_that_drop},
    subt, system,
    util::*,
};
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};
use std::sync::Arc;
use std::sync::Mutex;
use std::time::Instant;

/// What follows from the options about how this crate is compiled.
struct Plan {
    /// A part of the library is made, with its code, which is for the usual options.
    making: bool,
    /// Symbols, types and tokens get their numbers and places in one order, by one thread.
    in_order: bool,
    /// So many threads make the code, and all else if not `in_order`.
    threads: usize,
    /// Nobody said how many threads there are to be: where there is much to do, take more.
    free: bool,
}

impl Plan {
    /// `len`: the size of the first file.
    fn new(job: &Job, len: usize) -> Plan {
        let (o, free) = (job.o, job.o.threads == 0);
        // Nobody has a part of the library with others' options. One that is only there to join others has no code:
        // that would be made anew each time, and of all below it.
        let making = !job.trusted()
            && o.lib
            && if job.base.is_none() {
                o.name == "core"
            } else {
                inside() && realstd::with_code(&o.name)
            }
            && !o.rlib.is_empty()
            && o.loud
            && o.libopt;
        // Several threads make the code of core, alloc and std. That of the others is made in one order, so that they
        // are the same if they are made again.
        let threads = if making && job.base.is_some() && !matches!(&o.name[..], "alloc" | "std") {
            1
        } else if making && free {
            std::thread::available_parallelism().map_or(1, |n| n.get().min(8))
        } else if free {
            if len < 32 << 10 {
                1
            } else {
                8.min(1 + len / (32 << 10))
            }
        } else {
            o.threads
        };
        // With several threads, numbers and places come by chance. Programs do not show it, but images do; and those
        // that anybody may make again must fit what stands on them. For the images of the library the tables are to be
        // small and in order, too, as every program reads them.
        let in_order = job.lenient || job.trusted() || making || o.repro && o.lib;
        Plan { making, in_order, threads, free }
    }
}

/// How long the phases took, for `--time`.
struct Clock {
    start: Instant,
    last: Instant,
    phases: Vec<(&'static str, f64)>,
}

impl Clock {
    fn new() -> Self {
        let now = Instant::now();
        Clock { start: now, last: now, phases: vec![] }
    }
    /// The phase `name` ends now.
    fn mark(&mut self, name: &'static str) {
        let now = Instant::now();
        self.phases.push((name, (now - self.last).as_secs_f64() * 1e3));
        self.last = now;
    }
    /// Milliseconds since the start.
    fn total(&self) -> f64 {
        self.start.elapsed().as_secs_f64() * 1e3
    }
    fn text(&self) -> String {
        let l: Vec<String> = self.phases.iter().map(|(name, ms)| format!("{name} {ms:.2}")).collect();
        l.join("  ")
    }
}

/// Compiles `job` and writes the files that were asked for. The steps: read the text and cut it into tokens; find out
/// what is declared (`declare`) and of what types (`signatures`); write the image if it is a library; check the bodies
/// and make code of them (`bodies.rs`); make the instances that they ask for; link.
///
/// Errors of a phase are told at its end, and the next one does not begin: it relies on what this one has found right.
pub fn compile<C: Gen + 'static>(job: Job) -> Result<Arc<G>, Stop> {
    let mut clock = Clock::new();
    let at = match job.prev.as_deref() {
        // Among those of all, in the order in which they are read.
        Some(_) => image::Free::default(),
        None => job.base.as_ref().map_or(image::Free::default(), |b| b.free()),
    };
    let (src, len, at) = read(&job, at)?;
    if len < memory::MUCH {
        memory::huge_pages(false);
    }
    let plan = Plan::new(&job, len);
    let threads = if plan.in_order { 1 } else { plan.threads };
    par::start(plan.threads); // they can start while the tables are set up
    clock.mark("read");

    let g = Arc::new(globals(&job, &plan, src, len, at));
    if !project::on() {
        // The process ends soon, which gives all back at once.
        std::mem::forget(g.clone());
    }
    compile_in::<C>(&g, &job, plan, len, at, threads, clock)?;
    Ok(g)
}
/// `compile` in the tables `g`, with the text read.
fn compile_in<C: Gen + 'static>(
    g: &G,
    job: &Job,
    plan: Plan,
    len: usize,
    at: image::Free,
    mut threads: usize,
    mut clock: Clock,
) -> Result<(), Stop> {
    let o = job.o;
    let stopped = |e: CompileError| stopped(g, e);
    told(g, guard(|| symbols(g, job)))?;
    clock.mark("setup");
    subt("setup");

    let enter = || guard(|| enter(g, job, &plan, at));
    let runtime = if job.base.is_none() && inside() { RUNTIME } else { "" };
    let more = plan.free && !plan.in_order;
    let chunks = guard(|| load::load(g, enter, at, len, runtime, &mut threads, more)).and_then(|r| r);
    clock.mark("lex");
    subt("lex");
    let r = chunks.and_then(|chunks| guard(|| declare(g, job, chunks)));
    if r.is_err() && g.renamed() {
        return Err(Stop::Again);
    }
    if r.is_err() && named(g) {
        return Err(Stop::More);
    }
    r.map_err(stopped)?;
    let size = Size::of(g);
    if job.lenient {
        g.find_broken_blocks();
    }
    clock.mark("collect");

    let r = guard(|| signatures(g, o.lib));
    all_there(g)?;
    if r.as_ref().is_err_and(|e| superfluous(g, o, std::slice::from_ref(e))) {
        return Err(Stop::More);
    }
    r.map_err(stopped)?;
    lint::start(g, o.lib);
    g.strict.put(mention::strict(g));
    g.growing.put(g.codeless && crate::growing::occur(g));
    clock.mark("sigs");
    if plan.in_order {
        threads = plan.threads;
    }

    if job.lenient {
        return bodies_leniently::<C>(g, o, &size, threads);
    }
    if job.only_lib {
        if job.win.no == 0 {
            crate::instances::first_codes::<C>(g);
        }
        // Bodies and other crates add some rows, and from now on it cannot be read again.
        if shared::is_full(g.win.no, shared::rows_used(g.win.no) / 4) {
            return Err(Stop::Room);
        }
        project::finish(g, job.win.no as u64);
        return Ok(());
    }

    if job.win.no != 0 {
        return program::<C>(g, o, &size, threads, clock);
    }

    let mut lib: &mut [u8] = &mut [];
    if makes_image(job) {
        lib = told(g, guard(|| library::<C>(g, job, threads)))?;
        clock.mark("image");
        // Upstream has checked its bodies, and what cannot be compiled is told where it is used. `PRE=1` checks them.
        if inside() && std::env::var_os("PRE").is_none() && !o.rlib.is_empty() {
            return image::write(&o.rlib, lib, false).map_err(|e| {
                opts::error(&format!("cannot write `{}`: {e}", o.rlib), "");
                Stop::Failed
            });
        }
        if job.trusted() {
            let r = image::write(&o.rlib, lib, false);
            subt("image written");
            return r.map_err(|_| Stop::Failed);
        }
    }

    let errs = Errors::default();
    let bodies = Bodies::<C>::compile(g, o, &size, threads, plan.free, &errs);
    bodies.check_rest(o);
    let first = AtomicUsize::new(g.base.insts as usize);
    // Little of the program may be its own, and much be found behind it.
    let most = if job.base.is_none() {
        1
    } else if plan.free {
        8
    } else {
        threads
    };
    // The bodies say whether all begins again; the instances may be a hundred times as much as they.
    all_there(g)?;
    if lint::late(g) {
        subt("levels of lints in bodies: again");
        return Err(Stop::Again);
    }
    bodies.instances(&first, most, &size);
    connect_statics(g);
    if g.strict.peek() && !bodies.only_check && errs.none() {
        errs.list().extend(mention::walk(g, o.lib || o.cdylib));
    }
    subt("instances");
    all_there(g)?;
    if lint::late(g) {
        return Err(Stop::Again);
    }
    let warnings = lints(g, &errs);
    if !errs.none() && superfluous(g, o, &errs.list()) || errs.none() && !o.lib && changed_by_unnamed(g, o) {
        return Err(Stop::More);
    }
    if !errs.none() && lenient::worthwhile_for_syntax(g, &errs.list()) {
        return Err(Stop::Lenient);
    }
    let r = errs.tell(g);
    for e in &warnings {
        tell(g, "warning", e);
    }
    r?;
    if bodies.only_check {
        clock.mark("bodies");
        let r = outputs(g, o, lib, &[]);
        clock.mark("write");
        if o.time {
            eprintln!(
                "{} | total {:.2} ms | {} tokens, {} types | {threads} threads",
                clock.text(),
                clock.total(),
                size.tokens,
                g.tys.len()
            );
        }
        return r;
    }

    let Bodies { done: batches, places, workers, .. } = bodies;
    let batches = batches.slice(0, batches.len());
    let mut workers = workers.into_inner().unwrap();
    workers.sort_by_key(|c| c.0);
    // Never dropped: what is from an image cannot be.
    let mut cgs = std::mem::ManuallyDrop::new(workers.into_iter().map(|c| c.1).collect::<Vec<C>>());
    cgs.splice(0..0, g.old.parts.iter().map(|p| C::old(&p.raw)));
    clock.mark("bodies");
    if o.routines {
        print_routines(g, &cgs, batches, &places);
        return Ok(());
    }
    let order = arrange(g, &mut cgs, batches, &places, &first, &errs)?;
    reached_errors(g, &cgs, &order, &places)?;
    if o.map {
        link::show_all(g, &cgs, &order, &places, batches.len());
    }
    // How much there is to link shows only now: the program itself may be small, and what it uses of other crates
    // large. Waking them takes a tenth of a millisecond or two, for which there must be tables to write (`-g`) or much
    // code.
    if plan.free && order.batches.len() >= if g.lines { 256 } else { 4096 } {
        threads = threads.max(8);
    }
    let program = told(g, guard(|| C::link(g, &cgs, batches, &places, order, threads)))?;
    clock.mark("link");
    if o.map {
        print_places(g, batches, &places);
    }
    let n = program.len();
    outputs(g, o, lib, program.part(0, n))?;
    clock.mark("write");
    if o.time {
        statistics(g, &clock, &size, &cgs, places.len(), n, threads);
    }
    Ok(())
}

/// The rest of the way of a program of a project. Its fns are instances like all others, and what other programs have
/// made of the libraries is there already.
fn program<C: Gen + 'static>(g: &G, o: &opts::Opts, size: &Size, threads: usize, mut clock: Clock) -> Result<(), Stop> {
    let errs = Errors::default();
    let only = opts::Opts { bin: String::new(), ..o.clone() };
    let bodies = Bodies::<C>::compile(g, &only, size, threads, false, &errs);
    bodies.check_rest(o);
    if !errs.none() && superfluous(g, o, &errs.list()) || errs.none() && !o.lib && changed_by_unnamed(g, o) {
        return Err(Stop::More);
    }
    if !errs.none() && lenient::worthwhile_for_syntax(g, &errs.list()) {
        return Err(Stop::Lenient);
    }
    all_there(g)?;
    tell_all(g, &errs)?;
    clock.mark("bodies");
    put_together::<C>(g, o, threads, clock)
}

/// Some bodies of libraries have changed: puts program `g` together again, which has been compiled before.
pub fn link_again<C: Gen + 'static>(g: &G, o: &opts::Opts, threads: usize) -> Result<(), Stop> {
    put_together::<C>(g, o, threads, Clock::new())
}

/// Checks the bodies of `fns` in library `g` again, which other steps know to be all that has changed.
pub fn check_some(g: &G, fns: &[FnId]) -> Result<(), Stop> {
    let errs = Errors::default();
    let mut fx = fx::Fx::new(g);
    for f in fns {
        let read = errs.in_body(&mut fx, *f, |fx| {
            fx.func(*f);
            fx.publish();
        });
        // For the code that is made of it next.
        if read.is_some() {
            crate::instances::body_slot(g, *f).put(fx.b.keep(g));
        }
    }
    errs.check(g, || crate::life::bodies(g));
    show(true);
    if errs.none() {
        errs.check(g, || g.leaked());
    }
    show(false);
    all_there(g)?;
    errs.tell(g)
}

/// The code of program `g` of a project, whose bodies are right, and the program.
fn put_together<C: Gen + 'static>(g: &G, o: &opts::Opts, threads: usize, mut clock: Clock) -> Result<(), Stop> {
    let errs = Errors::default();
    let places: VArr<FnPlace, FnId> = VArr::new(g.fns.len() + 1);
    places.set_len(g.fns.len());
    project::Code::choose(g);
    // This may be the first program that makes code in its way.
    crate::instances::first_codes::<C>(g);
    // What any program has, and what is called from outside.
    if g.unwind {
        g.ask_unwind();
    }
    // On wasm the library says what a panic says.
    if g.target.arch != crate::target::Arch::Wasm32 {
        g.ask_report();
    }
    let mut roots = vec![];
    if let Some(main) = g.main.peek() {
        roots.push(CodeRef::of_fn(main));
    }
    let parts = g.unwind_fns.iter().chain([&g.report]).map(|x| x.load(Relaxed));
    roots.extend(parts.filter(|x| *x != NONE).map(CodeRef::of_instance));
    let own = |f: &FnId| *f >= g.base.fns && g.fns[*f].np == 0;
    let exports = g.exports.lock().unwrap();
    roots.extend(
        exports
            .iter()
            .filter_map(|x| x.0.as_fn())
            .filter(own)
            .map(|f| CodeRef::of_fn(f)),
    );
    drop(exports);
    let first = roots.clone();
    let mut asked = std::collections::HashSet::new();
    let order = loop {
        crate::instances::reach::<C>(g, &roots, threads, &errs);
        errs.tell(g)?;
        clock.mark("code");
        // Those of crates that this program does not stand on are for others.
        let mut cells: Vec<(u32, ConstId)> = g
            .cells
            .lock()
            .unwrap()
            .iter()
            .copied()
            .filter(|x| g.sees_item(x.1.bits()))
            .collect();
        // They were entered as threads came to them.
        cells.sort_by_cached_key(|x| shared::steady(x.1.bits()));
        *g.own_cells.lock().unwrap() = cells;
        connect_statics(g);
        let mut missing = vec![];
        let order =
            told(g, guard(|| link::order(g, g.codes.all::<C>(), &[], &places, &g.pbatch, &mut missing, &first)))?;
        clock.mark("order");
        if missing.is_empty() {
            break order;
        }
        // `reach` makes all that it is asked for, or there is an error. Several may refer to the same one.
        missing.sort_unstable();
        missing.dedup();
        if let Some(i) = missing.iter().find(|i| !asked.insert(**i)) {
            panic!("instance {i} has no code although it was asked for");
        }
        roots = missing.into_iter().map(CodeRef::of_instance).collect();
    };
    // Constants without a value count also where only code names them that is never made.
    if g.strict.peek() {
        errs.list().extend(mention::walk(g, false));
        errs.tell(g)?;
    }
    let cgs = g.codes.all::<C>();
    reached_errors(g, cgs, &order, &places)?;
    let program = told(g, guard(|| C::link(g, cgs, &[], &places, order, threads)))?;
    clock.mark("link");
    let n = program.len();
    let r = outputs(g, o, &mut [], program.part(0, n));
    link::image_is_written();
    r?;
    clock.mark("write");
    if o.time {
        eprintln!("program {}: {}", o.name, clock.text());
    }
    Ok(())
}

/// Has a program with these options other checks than an image that is `bare`, for overflow or of `ub_checks()`?
pub fn has_other_checks(o: &opts::Opts, bare: bool) -> bool {
    o.opt.has(opt::WRAP) != bare || (o.asserts && !o.routines) == bare
}

/// Checks the bodies of a library of a project, whose signatures are known.
pub fn check<C: Gen + 'static>(g: &G, o: &opts::Opts, threads: usize) -> Result<(), Stop> {
    let errs = Errors::default();
    let only = opts::Opts { bin: String::new(), ..o.clone() };
    let bodies = Bodies::<C>::compile(g, &only, &Size::of(g), threads, false, &errs);
    bodies.check_rest(&only);
    all_there(g)?;
    tell_all(g, &errs)
}

/// The errors and what the lints have found, once all bodies of the crate are checked.
fn tell_all(g: &G, errs: &Errors) -> Result<(), Stop> {
    let warnings = lints(g, errs);
    let r = errs.tell(g);
    for e in &warnings {
        tell(g, "warning", e);
    }
    r
}

/// `e` ends the reading of the declarations. A lenient go is the last one; before it this error is not told yet.
#[cold]
fn stopped(g: &G, e: CompileError) -> Stop {
    if shared::is_full(g.win.no, 0) {
        return Stop::Room;
    }
    if lenient::worthwhile(g, &e) {
        return Stop::Lenient;
    }
    if !g.lenient.on {
        report(g, &e);
        return Stop::Failed;
    }
    g.keep(e);
    let _ = Errors::default().tell(g);
    Stop::Failed
}

/// The end of a lenient go: the errors in bodies are told with those in declarations, and nothing is written.
#[cold]
fn bodies_leniently<C: Gen + 'static>(g: &G, o: &opts::Opts, size: &Size, threads: usize) -> Result<(), Stop> {
    g.mend_blocks();
    let errs = Errors::default();
    Bodies::<C>::compile(g, o, size, threads, false, &errs).check_main(o);
    let _ = errs.tell(g);
    Err(Stop::Failed)
}

/// How much the crate has to read, with all its files.
pub struct Size {
    pub tokens: usize,
    pub bytes: usize,
}

impl Size {
    fn of(g: &G) -> Size {
        Size {
            tokens: g.files.cuts.iter().map(|c| c.n as usize).sum(),
            bytes: g.files.cuts.iter().map(|c| c.e - c.s).sum(),
        }
    }
    /// Room for the code of one worker. It is only reserved, so it may be far too much.
    pub fn code(&self) -> usize {
        self.tokens * 64 + (1 << 28)
    }
}

fn makes_image(job: &Job) -> bool {
    job.o.lib && (job.trusted() || !(job.o.rlib.is_empty() && job.o.rmeta.is_empty()))
}

/// Is all there that was asked for so far? Else this go is in vain, also if it has found errors: they may be for want
/// of that.
fn all_there(g: &G) -> Result<(), Stop> {
    if shared::is_full(g.win.no, 0) {
        return Err(Stop::Room);
    }
    if lacking() {
        subt("lacks a crate: again");
        return Err(Stop::More);
    }
    let (drops, wanted) = (g.late_drops.load(Relaxed), std::mem::take(&mut *g.files.wanted.lock().unwrap()));
    if drops || !wanted.is_empty() {
        DROPS.set(drops);
        load::WANTED.set(wanted);
        subt("lacks a file or drops: again");
        return Err(Stop::Again);
    }
    Ok(())
}

/// The text of the first file, in its place among the tables, and its length.
fn read(job: &Job, at: image::Free) -> Result<(memory::Stretch, usize, image::Free), Stop> {
    let (input, room) = (&job.o.input[..], load::MADE + madetext::TEXT);
    if let Some(old) = job.prev.as_deref() {
        // Among the text of all, straight from the file.
        let fails = |e: String| {
            opts::error(&format!("{input}: {e}"), "");
            Stop::Failed
        };
        let path = project::real(job.env, input);
        let mut f = std::fs::File::open(&path).map_err(|e| fails(e.to_string()))?;
        let len = f.metadata().map_err(|e| fails(e.to_string()))?.len() as usize;
        let at = guard(|| image::Free {
            text: shared::take_text(len + load::PAD),
            toks: shared::take_tokens(job.win.no, len + load::PAD),
        })
        .map_err(|e| fails(e.msg))?;
        let to = old.src.room(at.text, len);
        // One that gets shorter meanwhile is like one that is changed: the next build sees that.
        std::io::Read::read_exact(&mut f, to).map_err(|e| fails(e.to_string()))?;
        return Ok((old.src.memory(), len, at));
    }
    let r = match &job.given {
        Some(l) => Ok(memory::copied(l[input], at.text, room)),
        None => match realstd::patched(input) {
            None => memory::map_file(input, at.text, room),
            Some(t) => t.map(|t| memory::copied(t, at.text, room)),
        },
    };
    r.map(|(src, len)| (src, len, at)).map_err(|e| {
        opts::error(&format!("{input}: {e}"), "");
        Stop::Failed
    })
}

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
fn globals(job: &Job, plan: &Plan, src: memory::Stretch, len: usize, at: image::Free) -> G {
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
        layout: o.layout,
        atys: fresh(job, cap),
        ready: Told::new(0),
        sigs: Told::new(false),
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
        lenient: Lenient::new(job.lenient),
    };
    if let Some(old) = job.prev.as_deref() {
        project::tables(old, &mut g);
    }
    g
}

/// The symbols that are there before the text is read.
fn symbols(g: &G, job: &Job) {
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

/// Puts the crate behind those that it may use, `job.base`: its root module, its name and settings, and the names of
/// the others in it.
fn enter(g: &G, job: &Job, plan: &Plan, at: image::Free) {
    let o = job.o;
    match &job.base {
        None => builtin(g),
        Some(b) if job.prev.is_some() => project::enter(job.prev.as_deref().unwrap(), g, b),
        Some(b) => b.load(g).unwrap_or_else(|e| fail(0, format!("cannot read `{}`: {e}", b.path))),
    }
    let foreign = pm::enter(g, &job.procs);
    g.mac
        .procs
        .put(!job.procs.is_empty() || job.externs.iter().any(|(_, id)| pm::reached_from(g, *id)));
    if g.mac.procs.peek() {
        g.note_foreign();
    }
    if job.lenient {
        g.make_wrong_type();
        crate::internal::try_out("lenient");
    }
    *g.base.get_mut() = first_own(g, job, at);
    if g.objs.len() == 0 {
        g.objs.push(ToldRef::new(Some(Box::leak(Box::new(Obj {
            unset: vec![],
            bytes: vec![],
            relocs: vec![],
            align: 1,
            cst: false,
            own: None,
            var: false,
            val: false,
        })))));
    }

    g.old.get_mut().making = plan.making;
    if plan.making {
        g.old.get_mut().modules = ModId::at(u32::MAX);
    }
    // No code of an image fits if the program is made otherwise.
    let bare = job.base.as_ref().is_some_and(|b| b.bare());
    if if plan.making {
        g.opt.has(opt::WRAP) != bare || g.ub == bare
    } else {
        has_other_checks(o, bare)
    } {
        g.old.mask.fetch_or(pre::CHECKS, Relaxed);
    }
    if !o.pre || !o.loud {
        g.old.mask.fetch_or(pre::ALL, Relaxed);
    }

    let root = g.modules.push(Module::default());
    g.root.put(root);
    // Core is the first crate of all.
    if o.lib && o.name == "core" && job.base.is_none() {
        g.core.set(ModuleRun::from(root));
        g.names.get_mut().reserve(1);
        g.names.set(ModId::TOP, lex::s::CORE, 0, root.def());
    }
    if inside() && job.base.is_some() && matches!(&o.name[..], "alloc" | "std") {
        g.names.get_mut().reserve(1);
        g.names.set(ModId::TOP, g.sym_of(&o.name, false), 0, root.def());
    }
    // Macros of the crate say `$crate`; that is a name above all crates.
    let dollar = g.new_text(b"$crate");
    g.names.get_mut().reserve(64 + job.externs.len()); // also for the macros of `core`
    g.names.set(ModId::TOP, dollar, 0, root.def());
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

    let mut cfgs = o.cfgs.clone();
    if !job.trusted() {
        cfgs.splice(
            0..0,
            g.target.cfgs(
                o.asserts && !plan.making,
                !g.opt.has(opt::WRAP) && !plan.making,
                g.ub && !plan.making,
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
        externs: job.externs.clone(),
        root,
        dollar,
        tok: g.base.tok,
        xtok: g.base.xtok,
        libs: o.libs.clone(),
        procs: job.procs.iter().map(|p| (p.name.clone(), p.path.clone())).collect(),
        vars: if inside() || job.procs.is_empty() && g.crates.iter().all(|c| c.procs.is_empty()) {
            String::new()
        } else {
            pm::vars(&g)
        },
        feats: Default::default(),
        named: "",
        limit: 0,
        params: 0,
    });
    if !plan.making {
        let l = g
            .crates
            .iter()
            .filter(|c| c.root != root && !g.in_lib(c.root))
            .map(|c| {
                let other = pre::Other {
                    ub: c.has("ub_checks") != g.ub,
                    overflow: c.has("overflow_checks") == g.opt.has(opt::WRAP),
                };
                (c.root, other)
            })
            .filter(|x| x.1 != Default::default())
            .collect();
        g.old.get_mut().odd = l;
    }

    name_externs(g, job, foreign);
    g.others
        .put(plan.making || !g.only_std() || !g.crates.last().unwrap().externs.is_empty() || !job.procs.is_empty());
    g.staged.put(
        if g.crates
            .iter()
            .any(|c| c.root >= g.old.modules && c.root != root && c.feats.has(Feature::StagedApi))
        {
            root
        } else {
            g.old.modules
        },
    );
    g.e15.tell((o.edition == "2015", g.crates.iter().any(|c| c.edition == "2015")));
    if job.base.is_some() && g.has_our_core() {
        prelude_of(g, &o.edition);
    }
    if job.base.is_some() {
        *g.mac.log.get_mut() = vec![(g.base.tok, 0), (g.base.xtok, 0)];
    }
}

/// Where what this crate declares begins in each table: behind what is there now.
fn first_own(g: &G, job: &Job, at: image::Free) -> image::Base {
    let n = |l: usize| l as u32;
    let base = image::Base {
        fns: FnId::at(n(g.fns.len())),
        consts: ConstId::at(n(g.consts.len())),
        adts: AdtId::at(n(g.adts.len())),
        aliases: AliasId::at(n(g.aliases.len())),
        traits: TraitId::at(n(g.traits.len())),
        timpls: TImplId::at(n(g.timpls.len())),
        impls: WrittenId::at(n(g.lib_impls.len())),
        tys: n(g.tys.len()),
        atys: ATyId::at(n(g.atys.len())),
        bounds: BoundId::at(n(g.bounds.len())),
        macs: n(g.mac.list.len()),
        objs: n(g.objs.len()).max(1),
        insts: n(g.insts.len()),
        clos: CloId::at(n(g.clos.len())),
        kinsts: KInstId::at(n(g.kinsts.len())),
        tok: at.toks as u32,
        // In a project the pieces of a crate lie between those of others: `G::mine` knows which are its own.
        xtok: g.mac.space.mark(),
        dr: match job.prev.as_deref() {
            Some(_) => g.mayd.peek(),
            None => job.base.as_ref().is_some_and(|b| b.drops()),
        },
    };
    match job.prev.as_deref() {
        None => base,
        // All crates of a project add to these tables at once: what is of the library is below its own numbers.
        Some(old) => {
            let old = &*old.base;
            image::Base {
                insts: old.insts,
                objs: old.objs,
                clos: old.clos,
                kinsts: old.kinsts,
                tys: old.tys,
                ..base
            }
        }
    }
}

/// Names the crates of `--extern` in the root module. `foreign`: the modules with the macros of `job.procs`.
fn name_externs(g: &G, job: &Job, foreign: Vec<ModId>) {
    let root = g.root.peek();
    for (n, id) in &g.crates.last().unwrap().externs {
        if job.o.no_prelude.contains(n) {
            continue;
        }
        let m = g.crates.iter().find(|c| c.id == *id).unwrap().root;
        g.names.set(root, EXT | g.sym_of(n, false), 0, m.def());
    }
    g.names.get_mut().reserve(foreign.len());
    for (p, m) in job.procs.iter().zip(foreign) {
        // It takes the place of the one in `proc_macro`, which has no rules.
        if p.name == "<quote>" {
            let q = mac::MACSYM | g.sym_of("quote", false);
            if let Some(c) = g.crates.iter().find(|c| c.name == "proc_macro" && c.metadata == "std") {
                let x = g.names.get(m, q).ty;
                g.names.set(c.root, q, 0, x);
            }
            continue;
        }
        g.names.set(root, EXT | g.sym_of(&p.name, false), 0, m.def());
    }
}

/// What the compiler adds to core.
const RUNTIME: &str = concat!(
    include_str!("lib/intrins.rs"),
    include_str!("lib/simd.rs"),
    "#[cfg(not(target_family = \"wasm\"))] mod pers_ { use crate::{intrinsics_::imp::*, \
                        prelude::v1::*};\n",
    include_str!("lib/pers.rs"),
    "}\n"
);

/// Finds out what the crate declares, from its tokens: modules, items, imports and macros.
fn declare(g: &G, job: &Job, chunks: Vec<collect::Chunk>) {
    let o = job.o;
    subt("-");
    if g.syms.macs.load(Relaxed) || project::on() {
        g.side.tell(g.toks.behind(lex::XMAX));
        if g.lines && g.sources.is_empty() {
            g.sources.tell(Words::over(memory::rows(lex::XMAX - X0 as usize)));
        }
        if !g.mac.core.peek() {
            let p = X0 as usize - mac::PTOKS;
            // The room for them, see `in_prelude`.
            let out = g.toks.room(p, mac::PTOKS);
            let n = mac::lex_prelude(g.src, load::MADE, out, &g.syms);
            mac::prelude(g, p as u32, n as u32);
        }
    }

    g.nsym.put(g.syms.count());
    collect::collect(g, chunks);
    #[cfg(debug_assertions)]
    g.check_places();
    if g.is_core() {
        lang_items(g);
        subt("lang items");
    } else {
        own_lang_items(g);
    }
    // Files that macros name may have added some.
    g.nsym.put(g.syms.count());
    g.files.known.tell(job.assets.clone());
    // In a project there is none: who needs a file in a body reads it then, also when a library is long done.
    g.files.kept.put(makes_image(job) && job.win.no == 0);
    g.assets();
    if !o.rlib.is_empty() {
        link::check_static_libs(g);
    }
    if !o.lib {
        g.has_static.put(link::has_static_libs(g));
    }
    g.nsym.put(g.syms.count());
    g.dfn0.put(FnId::new(g.fns.len()));
    g.direct.put(if g.connect() { FnId::at(u32::MAX) } else { g.base.fns });
    if !inside() && g.crates.iter().any(|c| c.name == "test" && c.metadata == "std") {
        test_named(g);
    }
    subt("imports");
}

/// Outside of core, `#[lang = ".."]` needs a feature, with which a crate may be what core is for others.
fn own_lang_items(g: &G) {
    let traits = g.own_traits().map(|i| (i.bits(), g.traits[i].lang, g.traits[i].tok));
    let adts = g.own_adts();
    let adts = adts.map(|i| (i.bits(), g.adts[i].lang, g.adts[i].tok));
    for (i, lang, tok) in traits.chain(adts).filter_map(|x| Some((x.0, x.1.get()?, x.2))) {
        if !g.feat(Feature::LangItems) {
            fail(tok, "the attribute `lang` is for the library only");
        }
        let item = &g.lang[lang as usize];
        if item.peek() != 0 {
            fail(tok, "found duplicate lang item");
        }
        item.set(i);
    }
}

/// The image of a library, for those that will use it.
fn library<C: Gen + 'static>(g: &G, job: &Job, threads: usize) -> &'static mut [u8] {
    let files = g.files.list();
    // Those of the attributes too: on another image they are given with the text.
    let libs = link::own_libs(g);
    let c = g.crates.get_mut().last_mut().unwrap();
    c.id = crate_id(g, c, &libs, &files);
    if g.is_core() || g.all_of_std() {
        names_that_drop(g);
    }
    if g.all_of_std() {
        flat_preludes(g);
    }
    if g.old.making {
        let errs = pre::make(g, threads, C::new(1 << 28, 1 << 20), |c, from| code_of_library(g, c, from, threads));
        if std::env::var_os("PRE").is_some() {
            eprintln!("{} instances, {} not made:", g.insts.len(), errs.len());
            for e in &errs {
                report(g, e);
            }
        }
    }
    fx::opaque::ends(g);
    let base = job.base.as_ref();
    let mut lib = image::save(g, base, threads, job.trusted() || job.o.repro, job.trusted());
    subt("image");
    if let (true, Some(b)) = (g.all_of_std(), base) {
        lib = image::bundle(lib, b, threads);
    }
    // What opaque types are is forgotten: these bodies are read again.
    *g.reading.lock().unwrap() = Default::default();
    g.lint.forget_bodies();
    g.lates.lock().unwrap().clear();
    lib
}

/// Makes the code of all instances after `from` in `c`, and says which cannot be made.
fn code_of_library<C: Gen>(g: &G, c: C, from: usize, threads: usize) -> (C, Vec<CompileError>) {
    let (l, errs) = (Mutex::new(vec![(0, c)]), Errors::default());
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
    let errs = std::mem::take(&mut *errs.list());
    (c, errs)
}

/// What the lints have found: those that are errors go to `errs`, the others come back.
fn lints(g: &G, errs: &Errors) -> Vec<CompileError> {
    if !errs.none() {
        return vec![];
    }
    let (hard, warnings): (Vec<_>, Vec<_>) = lint::finish(g).into_iter().partition(|x| x.1);
    errs.list().extend(hard.into_iter().map(|x| x.0));
    warnings.into_iter().map(|x| x.0).collect()
}

/// Puts the code of the program in order. That may show that instances are still to be made.
fn arrange<C: Gen>(
    g: &G,
    cgs: &mut Vec<C>,
    batches: &[link::Batch],
    places: &VArr<FnPlace, FnId>,
    first: &AtomicUsize,
    errs: &Errors,
) -> Result<link::Order, Stop> {
    loop {
        let mut missing = vec![];
        let order = told(g, guard(|| link::order(g, cgs, batches, places, &g.pbatch, &mut missing, &[])))?;
        subt("order");
        if missing.is_empty() {
            return Ok(order);
        }
        subt("made late");
        // Only code and objects of an image have named these instances, whose own code does not do.
        missing.sort_unstable();
        for i in missing {
            if i < g.base.insts {
                g.again(i, 0);
            }
        }
        // The last worker makes them, behind what it has.
        let l = Mutex::new(vec![(cgs.len() - 1 - g.old.parts.len(), cgs.pop().unwrap())]);
        instances(g, &l, &g.pbatch, first, false, errs);
        errs.tell(g)?;
        cgs.push(l.into_inner().unwrap().pop().unwrap().1);
    }
}

/// What is declared in an `extern` block and assembly defines, see `asm::sections`, or a program for a library below
/// it: the slot for the address of the static becomes a pointer to it, and nobody asks the loader.
fn connect_statics(g: &G) {
    let statics = g.asm_statics.lock().unwrap();
    if statics.is_empty() && g.connected.is_empty() {
        return;
    }
    g.cells_here().lock().unwrap().retain(|&(cell, c)| {
        let own = g.meant_static(c).map(|own| g.consts[own].obj.peek());
        let in_asm = || statics.get(g.link_name_of(&g.consts[c])).copied();
        let Some(object) = own.or_else(in_asm) else { return true };
        let pointer = Obj {
            unset: vec![],
            bytes: vec![0; g.pw as usize],
            relocs: vec![(0, object, 0)],
            align: g.pw,
            cst: false,
            own: Some(c),
            var: true,
            val: false,
        };
        g.change_object(cell as usize, pointer);
        false
    });
}

/// Errors in instances that the program only has if it reaches them.
fn reached_errors<C: Gen>(g: &G, cgs: &[C], order: &link::Order, places: &VArr<FnPlace, FnId>) -> Result<(), Stop> {
    // Those of other programs of a project are among them.
    let unsure = g.unsure.lock().unwrap().clone();
    if unsure.is_empty() {
        return Ok(());
    }
    let l: Vec<CodeRef> = unsure.iter().map(|x| x.0).collect();
    if let Some(i) = link::first_reached(g, cgs, order, places, &l) {
        report(g, &unsure.iter().find(|x| x.0 == i).unwrap().1);
        return Err(Stop::Failed);
    }
    if let Some(e) = mention::main(g) {
        report(g, &e);
        return Err(Stop::Failed);
    }
    Ok(())
}

/// Where the fns of the crate are in the program, for profiles.
fn print_places(g: &G, batches: &[link::Batch], places: &VArr<FnPlace, FnId>) {
    let mut at = 0x1_0000_0400u64;
    for b in batches {
        for f in b.fns() {
            if !g.fns[f].has_body() {
                continue;
            }
            if let Some((_, place)) = places[f].batch() {
                println!("{:x} {}", at + (place - b.start) as u64, g.name(g.fns[f].name));
            }
        }
        at += (b.end - b.start) as u64;
    }
}

/// Prints how long all took and how much there was. `fns`: those of all crates, `written`: the bytes of the program.
fn statistics<C: Gen>(g: &G, clock: &Clock, size: &Size, cgs: &[C], fns: usize, written: usize, threads: usize) {
    subt(&format!("{} sets of tables,", fx::MADE.load(Relaxed)));
    let total = clock.total();
    let lines: usize = g
        .files
        .cuts
        .iter()
        .map(|c| g.src[c.s..c.e].iter().filter(|c| **c == b'\n').count())
        .sum();
    let sum = |of: fn(&cg::Stats) -> usize| cgs.iter().map(|c| of(c.stats())).sum::<usize>();
    eprintln!(
        "{} | total {total:.2} ms | {:.2} Mlines/s, {lines} lines, {} tokens, {fns} fns, {} types | ir {} \
        code {} B out {written} B | {threads} threads | spills {} reg {}/{}",
        clock.text(),
        lines as f64 / total / 1e3,
        size.tokens,
        g.tys.len(),
        sum(|s| s.insts),
        sum(|s| s.bytes),
        sum(|s| s.spills),
        sum(|s| s.reglocals),
        sum(|s| s.locals),
    );
}

/// Removes a file. While it is open its memory stays, and to give that back takes
/// a third of the time that writing takes: a thread does it meanwhile, if the new file has `n` bytes and that is much.
fn remove(path: &str, n: usize) {
    let old = if cfg!(target_os = "linux") && n > 1 << 20 {
        std::fs::File::open(path).ok()
    } else {
        None
    };
    let _ = std::fs::remove_file(path);
    if let Some(f) = old {
        memory::aside(move || drop(f));
    }
}

/// Writes all files that were asked for. `lib`: the image of a library, `bin`: the program.
fn outputs(g: &G, o: &opts::Opts, lib: &mut [u8], bin: &[u8]) -> Result<(), Stop> {
    assert!(!g.lenient.on, "a program with errors is written");
    // Somebody may have asked whether something holds, and taken that for a no.
    if crate::limits::full().is_some() {
        crate::limits::tell();
        return Err(Stop::Failed);
    }
    use std::os::unix::fs::OpenOptionsExt;
    let one = |f: &str, what: &str, r: std::io::Result<()>| match r {
        Ok(()) => {
            opts::wrote(f, what);
            Ok(())
        }
        Err(e) => {
            opts::error(&format!("cannot write `{f}`: {e}"), "");
            Err(Stop::Failed)
        }
    };
    if !o.dep.is_empty() {
        if let Err(e) = std::fs::write(&o.dep, load::dep_info(g, &o.about)) {
            opts::error(&format!("error writing dependencies to `{}`: {e}", o.dep), "");
            return Err(Stop::Failed);
        }
        opts::wrote(&o.dep, "dep-info");
    }
    if !o.dir.is_empty() && std::fs::create_dir_all(&o.dir).is_err() {
        opts::error("failed to find or create the directory specified by `--out-dir`", "");
        return Err(Stop::Failed);
    }
    // `autocfg`, with which build scripts try what the compiler can, asks for this, only to see whether it fails.
    if !o.ll.is_empty() {
        one(&o.ll, "llvm-ir", std::fs::write(&o.ll, "; derust does not use LLVM and has no such code.\n"))?;
    }
    // An image of the library has its time in it all the same: else each program would read all of it.
    let plain = o.repro && !inside();
    if !o.rmeta.is_empty() {
        let r = if o.lib {
            image::write(&o.rmeta, lib, plain)
        } else {
            std::fs::write(&o.rmeta, "")
        };
        one(&o.rmeta, "metadata", r)?;
    }
    if !o.rlib.is_empty() {
        let special = image::special(&o.rlib);
        if !special {
            let _ = std::fs::remove_file(&o.rlib);
        }
        // Both files are the same.
        let linked = !o.rmeta.is_empty() && !special && std::fs::hard_link(&o.rmeta, &o.rlib).is_ok();
        let r = if linked {
            Ok(())
        } else {
            image::write(&o.rlib, lib, plain)
        };
        one(&o.rlib, "link", r)?;
        for file in &o.absent {
            std::fs::write(file, opts::NOT_MADE).map_err(|e| {
                opts::error(&format!("cannot write `{file}`: {e}"), "");
                Stop::Failed
            })?;
        }
    }
    if !o.bin.is_empty() {
        let r = if image::special(&o.bin) {
            std::fs::write(&o.bin, bin)
        } else {
            remove(&o.bin, bin.len());
            std::fs::OpenOptions::new()
                .write(true)
                .create_new(true)
                .mode(0o755)
                .open(&o.bin)
                .and_then(|mut f| system::write_all(&mut f, bin))
        };
        one(&o.bin, "link", r)?;
    }
    Ok(())
}

/// For each fn `rt_..`: its name, code, signature on wasm, and relocations, whose targets are such fns too, or the
/// panic routine.
fn print_routines<C: Gen>(g: &G, cgs: &[C], batches: &[link::Batch], fnpos: &VArr<FnPlace, FnId>) {
    let l: Vec<FnId> = g
        .own_fns()
        .filter(|f| g.fns[*f].has_body() && g.name(g.fns[*f].name).starts_with("rt_"))
        .collect();
    println!("{} {}", g.target.arch as u32, l.len());
    for &f in &l {
        let Some((batch, s)) = fnpos[f].batch() else { continue };
        let b = batches[batch.row()];
        let c = &cgs[b.worker as usize];
        let e = b
            .fns()
            .filter(|x| g.fns[*x].has_body())
            .filter_map(|x| fnpos[x].batch())
            .map(|x| x.1)
            .filter(|x| *x > s)
            .min()
            .unwrap_or(b.end);
        let hex: String = c
            .code()
            .part(s as usize, e as usize)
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
                    if let cg::RelocTarget::Code(code) = r.refers_to() {
                        let place = if let Some(i) = code.as_instance() {
                            let name = routines::NAMES[routine_of(g.inst(i as usize).f).unwrap() as usize];
                            l.iter().position(|x| g.name(g.fns[*x].name)[3..] == *name)
                        } else {
                            l.iter().position(|x| Some(*x) == code.as_fn())
                        };
                        place.unwrap_or_else(|| {
                            panic!("a routine may only call others: {:x} in {}", r.target, g.name(g.fns[f].name))
                        }) as u32
                    } else if r.target == cg::RPANIC {
                        NONE
                    } else if g.target.arch == crate::target::Arch::Wasm32 && r.target >> 29 == crate::wasm::RSIG >> 29
                    {
                        cg::INDIRECT
                    } else {
                        panic!("a routine may only call others: {:x} in {}", r.target, g.name(g.fns[f].name))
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

/// The types, traits and fns that the compiler knows by number.
fn builtin(g: &G) {
    let (pw, pk) = (g.pw, g.pk);
    g.names.get_mut().reserve(16);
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
    g.modules.push(Module::default());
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

/// What tells a crate from others: all that it is made from. Not in which image, or by how many threads.
fn crate_id(g: &G, c: &Crate, libs: &[(String, link::LibKind)], files: &[&load::File]) -> u64 {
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
        s(&k.number().to_string());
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
