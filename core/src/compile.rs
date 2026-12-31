//! Compiles one crate, from its text to the files that were asked for.
mod builtin;
mod declare;
mod enter;
mod files;
mod library;
mod show;
mod tables;

use crate::{
    bodies::Bodies,
    cg::Gen,
    decls::signatures,
    drive::{changed_by_unnamed, lacking, named, superfluous, Again, Job, Stop},
    fx,
    glob::*,
    image, inside,
    instances::instances,
    link::{self, FnPlace},
    lint, load, memory, mention, opt, opts, par, project, realstd,
    report::{report, tell, told, Errors},
    shared, subt,
    util::*,
};
use declare::{declare, BOXES, RUNTIME};
use enter::enter;
use files::{outputs, read};
use library::{library, makes_image};
use show::Clock;
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::{Arc, Mutex};
use tables::{globals, symbols};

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
        let in_order = job.trusted() || making || o.repro && o.lib;
        Plan { making, in_order, threads, free }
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
    Build { g: &g, job: &job, plan, threads, clock }.run::<C>(len, at)?;
    Ok(g)
}

/// A crate on its way, with its text read.
struct Build<'a> {
    g: &'a G,
    job: &'a Job<'a>,
    plan: Plan,
    /// So many work at once now.
    threads: usize,
    clock: Clock,
}

impl Build<'_> {
    /// `len`: the size of the first file; `at`: where it lies among the texts, and its tokens.
    fn run<C: Gen + 'static>(mut self, len: usize, at: image::Free) -> Result<(), Stop> {
        let (g, job, o) = (self.g, self.job, self.job.o);
        let size = self.declarations(len, at)?;
        let errs = Errors::default();
        // They stay, for the bodies whose headers are among them; each is told once.
        for wrong in g.wrong.lock().unwrap().iter() {
            errs.add(g, wrong.clone());
        }
        if job.only_lib || job.win.no != 0 {
            errs.tell(g)?;
        }
        if job.only_lib {
            return for_others::<C>(g, job);
        }
        if job.win.no != 0 {
            return program::<C>(g, o, &size, self.threads, self.clock);
        }

        let mut lib: &mut [u8] = &mut [];
        if g.broken.peek() {
            let first = AtomicUsize::new(g.base.insts as usize);
            self.bodies::<C>(&size, &first, &errs)?;
            unreachable!("an error is known")
        }
        if makes_image(job) {
            lib = told(g, guard(|| library::<C>(g, job, self.threads)))?;
            self.clock.mark("image");
            if let Some(end) = image_is_all(job, lib) {
                return end;
            }
        }
        let first = AtomicUsize::new(g.base.insts as usize);
        let bodies = self.bodies::<C>(&size, &first, &errs)?;
        if bodies.only_check {
            self.write_checked(&size, lib)
        } else {
            self.link(&size, bodies, &first, &errs, lib)
        }
    }

    /// Finds out what is declared, and of what types.
    fn declarations(&mut self, len: usize, at: image::Free) -> Result<Size, Stop> {
        let (g, job, o) = (self.g, self.job, self.job.o);
        told(g, guard(|| symbols(g, job)))?;
        self.clock.mark("setup");
        subt("setup");

        let enter = || guard(|| enter(g, job, &self.plan, at));
        let runtime = match &job.o.name[..] {
            _ if !inside() => "",
            _ if job.base.is_none() => RUNTIME,
            "alloc" => BOXES,
            _ => "",
        };
        let more = self.plan.free && !self.plan.in_order;
        let threads = &mut self.threads;
        let chunks = guard(|| load::load(g, enter, at, len, runtime, threads, more)).and_then(|r| r);
        self.clock.mark("lex");
        subt("lex");
        let r = chunks.and_then(|chunks| guard(|| declare(g, job, chunks)));
        if r.is_err() && g.renamed() {
            return Err(Stop::Again(Again::default()));
        }
        if let Some(stop) = r.as_ref().err().and_then(|_| named(g)) {
            return Err(stop);
        }
        r.map_err(|e| stopped(g, e))?;
        let size = Size::of(g);
        self.clock.mark("collect");

        let r = guard(|| signatures(g, o.lib, self.threads));
        all_there(g)?;
        if let Some(stop) = r.as_ref().err().and_then(|e| superfluous(g, o, std::slice::from_ref(e))) {
            return Err(stop);
        }
        r.map_err(|e| stopped(g, e))?;
        lint::start(g, o.lib);
        g.strict.put(mention::strict(g));
        g.growing.put(g.codeless && !g.broken.peek() && crate::growing::occur(g));
        self.clock.mark("sigs");
        if self.plan.in_order {
            self.threads = self.plan.threads;
        }
        Ok(size)
    }

    /// Checks the bodies and makes code of them, and of the instances that they ask for. `first`: the next instance
    /// to be made.
    fn bodies<'e, C: Gen + 'static>(
        &self,
        size: &Size,
        first: &AtomicUsize,
        errs: &'e Errors,
    ) -> Result<Bodies<'e, C>, Stop>
    where
        Self: 'e,
    {
        let (g, o) = (self.g, self.job.o);
        let bodies = Bodies::<C>::compile(g, o, size, self.threads, self.plan.free, errs);
        bodies.check_rest(o);
        let wrong = std::mem::take(&mut *g.wrong.lock().unwrap());
        if g.broken.peek() || !wrong.is_empty() {
            for wrong in wrong {
                errs.add(g, wrong);
            }
            return Err(errs.tell(g).err().unwrap_or(Stop::Failed));
        }
        // Little of the program may be its own, and much be found behind it.
        let most = if self.job.base.is_none() {
            1
        } else if self.plan.free {
            8
        } else {
            self.threads
        };
        // The bodies say whether all begins again; the instances may be a hundred times as much as they.
        all_there(g)?;
        if lint::late(g) {
            subt("levels of lints in bodies: again");
            return Err(Stop::Again(Again::default()));
        }
        begin_again(g, o, errs)?;
        bodies.instances(first, most, size);
        connect_statics(g);
        if g.strict.peek() && !bodies.only_check && errs.none() {
            errs.list().extend(mention::walk(g, o.lib || o.cdylib));
        }
        subt("instances");
        all_there(g)?;
        if lint::late(g) {
            return Err(Stop::Again(Again::default()));
        }
        let warnings = lints(g, errs);
        begin_again(g, o, errs)?;
        tell_with(g, errs, &warnings)?;
        Ok(bodies)
    }

    /// The end for a crate that is no program: `lib` is its image.
    fn write_checked(mut self, size: &Size, lib: &mut [u8]) -> Result<(), Stop> {
        self.clock.mark("bodies");
        let r = outputs(self.g, self.job.o, lib, &[]);
        self.clock.mark("write");
        if self.job.o.time {
            eprintln!(
                "{} | total {:.2} ms | {} tokens, {} types | {} threads",
                self.clock.text(),
                self.clock.total(),
                size.tokens,
                self.g.terms.end() as usize,
                self.threads
            );
        }
        r
    }

    /// Makes one program of the code.
    fn link<C: Gen + 'static>(
        mut self,
        size: &Size,
        bodies: Bodies<C>,
        first: &AtomicUsize,
        errs: &Errors,
        lib: &mut [u8],
    ) -> Result<(), Stop> {
        let (g, o) = (self.g, self.job.o);
        let Bodies { done: batches, places, workers, .. } = bodies;
        let batches = batches.slice(0, batches.len());
        let mut workers = workers.into_inner().unwrap();
        workers.sort_by_key(|c| c.0);
        // Never dropped: what is from an image cannot be.
        let mut cgs = std::mem::ManuallyDrop::new(workers.into_iter().map(|c| c.1).collect::<Vec<C>>());
        cgs.splice(0..0, g.old.parts.iter().map(|p| C::old(&p.raw)));
        self.clock.mark("bodies");
        if o.routines {
            show::routines(g, &cgs, batches, &places);
            return Ok(());
        }
        let order = arrange(g, &mut cgs, batches, &places, first, errs)?;
        reached_errors(g, &cgs, &order, &places)?;
        if o.map {
            link::show_all(g, &cgs, &order, &places, batches.len());
        }
        // How much there is to link shows only now: the program itself may be small, and what it uses of other crates
        // large. Waking them takes a tenth of a millisecond or two, for which there must be tables to write (`-g`) or
        // much code.
        if self.plan.free && order.batches.len() >= if g.lines { 256 } else { 4096 } {
            self.threads = self.threads.max(8);
        }
        let program = told(g, guard(|| C::link(g, &cgs, batches, &places, order, self.threads)))?;
        self.clock.mark("link");
        if o.map {
            show::places(g, batches, &places);
        }
        let n = program.len();
        outputs(g, o, lib, program.part(0, n))?;
        self.clock.mark("write");
        if o.time {
            show::statistics(g, &self.clock, size, &cgs, places.len(), n, self.threads);
        }
        Ok(())
    }
}

/// The end for a library of a project: the others can use it.
fn for_others<C: Gen + 'static>(g: &G, job: &Job) -> Result<(), Stop> {
    if job.win.no == 0 {
        crate::instances::first_codes::<C>(g);
    }
    // Bodies and other crates add some rows, and from now on it cannot be read again.
    if shared::is_full(g.win.no, shared::rows_used(g.win.no) / 4) {
        return Err(Stop::Room);
    }
    project::finish(g, job.win.no as u64);
    Ok(())
}

/// Writes the image of a crate if that is all there is to do.
fn image_is_all(job: &Job, lib: &mut [u8]) -> Option<Result<(), Stop>> {
    let file = &job.o.rlib;
    // Upstream has checked its bodies, and what cannot be compiled is told where it is used. `PRE=1` checks them.
    if inside() && std::env::var_os("PRE").is_none() && !file.is_empty() {
        return Some(image::write(file, lib, false).map_err(|e| {
            opts::error(&format!("cannot write `{file}`: {e}"), "");
            Stop::Failed
        }));
    }
    if job.trusted() {
        let r = image::write(file, lib, false);
        subt("image written");
        return Some(r.map_err(|_| Stop::Failed));
    }
    None
}

/// Is this go in vain, as the crate has to be read with other crates or in another way?
fn begin_again(g: &G, o: &opts::Opts, errs: &Errors) -> Result<(), Stop> {
    let stop = match errs.none() {
        false => superfluous(g, o, &errs.list()),
        true if !o.lib => changed_by_unnamed(g, o),
        true => None,
    };
    stop.map_or(Ok(()), Err)
}

/// The rest of the way of a program of a project. Its fns are instances like all others, and what other programs have
/// made of the libraries is there already.
fn program<C: Gen + 'static>(g: &G, o: &opts::Opts, size: &Size, threads: usize, mut clock: Clock) -> Result<(), Stop> {
    let errs = Errors::default();
    let only = opts::Opts { bin: String::new(), ..o.clone() };
    let bodies = Bodies::<C>::compile(g, &only, size, threads, false, &errs);
    bodies.check_rest(o);
    begin_again(g, o, &errs)?;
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
        let read = errs.in_body(&mut fx, *f, |fx| fx.read_fn(*f, fx::BodyForm::Checked));
        // For the code that is made of it next.
        if read.is_some() {
            crate::instances::body_slot(g, *f).put(fx.b.keep(g));
        }
    }
    show(true);
    if errs.none() {
        errs.check(g, || g.answer_later());
    }
    show(false);
    all_there(g)?;
    errs.tell(g)
}

/// What any program of a project has, and what is called from outside.
fn roots(g: &G) -> Vec<CodeRef> {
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
    let own = |f: &FnId| *f >= g.base.fns && !g.fns[*f].is_generic();
    let exports = g.exports.lock().unwrap();
    roots.extend(exports.iter().filter_map(|x| x.0.as_fn()).filter(own).map(CodeRef::of_fn));
    roots
}

/// The slots for addresses that program `g` uses. Those of crates that it does not stand on are for others.
fn own_cells(g: &G) -> Vec<(u32, ConstId)> {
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
    cells
}

/// The code of program `g` of a project, whose bodies are right, and the program.
fn put_together<C: Gen + 'static>(g: &G, o: &opts::Opts, threads: usize, mut clock: Clock) -> Result<(), Stop> {
    let errs = Errors::default();
    let places: VArr<FnPlace, FnId> = VArr::new(g.fns.len() + 1);
    places.set_len(g.fns.len());
    project::Code::choose(g);
    // This may be the first program that makes code in its way.
    crate::instances::first_codes::<C>(g);
    let mut roots = roots(g);
    let first = roots.clone();
    let mut asked = std::collections::HashSet::new();
    let order = loop {
        crate::instances::reach::<C>(g, &roots, threads, &errs);
        errs.tell(g)?;
        clock.mark("code");
        *g.own_cells.lock().unwrap() = own_cells(g);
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
    tell_with(g, errs, &warnings)
}
fn tell_with(g: &G, errs: &Errors, warnings: &[CompileError]) -> Result<(), Stop> {
    let r = errs.tell(g);
    for e in warnings {
        tell(g, "warning", e);
    }
    r
}

/// `e` ends the reading of the declarations.
#[cold]
fn stopped(g: &G, e: CompileError) -> Stop {
    if shared::is_full(g.win.no, 0) {
        return Stop::Room;
    }
    let wrong = std::mem::take(&mut *g.wrong.lock().unwrap());
    if wrong.is_empty() {
        report(g, &e);
        return Stop::Failed;
    }
    let errs = Errors::default();
    wrong.into_iter().chain([e]).for_each(|wrong| errs.add(g, wrong));
    errs.tell(g).err().unwrap_or(Stop::Failed)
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

/// Is all there that was asked for so far? Else this go is in vain, also if it has found errors: they may be for want
/// of that.
fn all_there(g: &G) -> Result<(), Stop> {
    if shared::is_full(g.win.no, 0) {
        return Err(Stop::Room);
    }
    if let Some(stop) = lacking(g) {
        subt("lacks a crate: again");
        return Err(stop);
    }
    let (drops, files) = (g.late_drops.load(Relaxed), std::mem::take(&mut *g.files.wanted.lock().unwrap()));
    if drops || !files.is_empty() {
        subt("lacks a file or drops: again");
        return Err(Stop::Again(Again { files, drops }));
    }
    Ok(())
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
