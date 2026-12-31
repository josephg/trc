//! The bodies of the crate: read, checked, and made into code, by several threads.
//!
//! A fn without parameters becomes code at once. Of a generic one only the IR is kept (`G::gbodies`), and
//! `instances.rs` makes the code for the types that are asked for. That way go some others, too: fns that define an
//! opaque type, as others must know the type first, and short ones that are to be taken in by their callers.
use crate::lex::Token;
use crate::{
    attrform, ceval,
    cg::Gen,
    compile::Size,
    dump,
    fx::{self, BodyForm, Fx},
    glob::{self, *},
    impls::reveal_impls,
    inline::Inl,
    instances::{body_slot, instances, own_body, seen, DUMP},
    keys::BatchId,
    lex, life,
    link::{self, Batch, FnPlace},
    mac, mention, opt, opts,
    par::par,
    report::{end_of_root, foreign_main, no_main, without_main, Errors},
    subt, target, uncalled,
    util::*,
};
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::Mutex;

/// `-Z body-order`, for tests: the program must not depend on which body is read after which.
#[derive(Clone, Copy, PartialEq)]
pub enum Order {
    Usual,
    /// The last batch first.
    Back,
    /// Nothing is left of any other body when one is read.
    Alone,
    /// Shuffled, by this seed: bodies, the instances that a program needs, and the crates of a project.
    Mixed(u32),
}
impl Order {
    /// Shuffles `l`, if that is asked for.
    pub fn mix<T>(self, l: &mut [T]) {
        let Order::Mixed(seed) = self else { return };
        for i in (1..l.len()).rev() {
            let chance =
                crate::util::mix(((seed as u64) << 32 | i as u64) ^ 0x9E37_79B9_7F4A_7C15, 0xD6E8_FEB8_6659_FD93);
            l.swap(i, (chance >> 8) as usize % (i + 1));
        }
    }
}

/// The bodies of a crate on their way to code. Fns that lie next to each other form a batch, which one thread does.
pub struct Bodies<'a, C> {
    g: &'a G,
    errs: &'a Errors,
    /// There is no program to write.
    pub only_check: bool,
    /// rustc makes the code of all fns of a library that have no parameters. Here a program does that which needs them,
    /// but what is wrong then is to be told now.
    is_library: bool,
    /// See `instances::seen`.
    seen: bool,
    /// So many threads have nothing to do while a single batch is compiled.
    spare: usize,
    /// As the fns were cut, without code.
    batches: Vec<Batch>,
    next: AtomicUsize,
    /// For the first pass over them, see `read_short`.
    next_short: AtomicUsize,
    short_done: AtomicUsize,
    /// The batches with their code.
    pub done: VArr<Batch>,
    /// Where the code of each fn is.
    pub places: VArr<FnPlace, FnId>,
    /// For each fn of this crate whether nobody calls it. Empty: not known.
    idle: Vec<bool>,
    /// Fns that have been read before all others, see `read_definers`.
    definers: Vec<FnId>,
    /// Each thread leaves its number and its code here.
    pub workers: Mutex<Vec<(usize, C)>>,
}

/// What a thread has for its bodies.
struct Worker<'g, C> {
    fx: Fx<'g>,
    inl: Option<Inl<'g>>,
    code: C,
}

impl<'a, C: Gen + 'static> Bodies<'a, C> {
    /// Reads and compiles all bodies. `free`: there may be more threads than `threads`.
    pub fn compile(g: &'a G, o: &opts::Opts, size: &Size, threads: usize, free: bool, errs: &'a Errors) -> Self {
        let only_check = o.bin.is_empty();
        let fns = g.fns.len().min(g.dfn0.peek().row());
        let batches = cut(g, fns);
        let places: VArr<FnPlace, FnId> = VArr::new(fns + 1);
        places.set_len(fns);
        let done: VArr<Batch> = VArr::new(batches.len() + 1);
        done.set_len(batches.len());
        let items = g.cut_items();

        let definers = read_definers(g, &places, errs);
        if !g.dumps.lock().unwrap().is_empty() && errs.none() {
            dump::layouts(g).into_iter().for_each(|e| errs.add(g, e));
        }
        let seen = seen(g);
        g.seen.store(seen, Relaxed);
        let idle = if only_check || o.routines {
            vec![]
        } else {
            uncalled::find(g, FnId::new(fns))
        };
        subt("fns that nobody calls");
        let bodies = Bodies {
            g,
            errs,
            only_check,
            is_library: !o.rlib.is_empty(),
            seen,
            spare: match batches.len() {
                1 if free => 8,
                1 => threads,
                _ => 0,
            },
            batches,
            next: AtomicUsize::new(0),
            next_short: AtomicUsize::new(0),
            short_done: AtomicUsize::new(0),
            done,
            places,
            idle,
            definers,
            workers: Mutex::new(vec![]),
        };

        let mut order: Vec<usize> = (0..bodies.batches.len()).collect();
        match g.body_order {
            Order::Back => order.reverse(),
            other => other.mix(&mut order),
        }
        let next_item = AtomicUsize::new(0);
        par(threads.min(bodies.batches.len()), |number| {
            if number != 0 {
                crate::internal::try_out("a thread beside the first");
            }
            let mut w = Worker {
                fx: Fx::new(g),
                inl: (g.opt.has(opt::INLINE) && !only_check).then(|| Inl::new(g)),
                // Nothing is made if this is only a check.
                code: if only_check {
                    C::new(1 << 16, 1 << 10)
                } else {
                    C::new(size.code(), size.bytes / 5 / threads)
                },
            };
            w.fx.checks_alone = only_check && g.win.no == 0;
            if g.short != 0 {
                bodies.read_short(&mut w);
            }
            loop {
                let Some(i) = order.get(bodies.next.fetch_add(1, Relaxed)) else {
                    break;
                };
                bodies.batch(&mut w, number, *i);
            }
            // Who has no more bodies looks at the items.
            while let Some(x) = items.get(next_item.fetch_add(1, Relaxed)) {
                errs.check(g, || g.check_cut(*x));
            }
            bodies.workers.lock().unwrap().push((number, w.code));
        });
        bodies.read_again();
        subt("batches");
        bodies.exports();
        errs.check(g, || {
            attrform::doc_macros(g);
            attrform::forbids(g)
        });
        errs.check(g, || life::bodies(g));
        bodies
    }

    fn put_off(&self, fx: &mut Fx, f: FnId) {
        fx.anew();
        self.g.put_off.lock().unwrap().push(f);
    }

    /// Reads the bodies that had to wait for others, now that one thread is left.
    fn read_again(&self) {
        let g = self.g;
        let mut all = std::mem::take(&mut *g.put_off.lock().unwrap());
        if all.is_empty() || !self.errs.none() {
            return;
        }
        // The order in which the threads came to them must not matter.
        all.sort_unstable();
        let mut fx = Fx::new(g);
        for f in all {
            match own_body(g, f, &mut fx) {
                Ok(()) if g.fns[f].is_generic() => {}
                Ok(()) if self.idle.get(f.row() - g.base.fns.row()) == Some(&true) => {
                    self.places.set(f, FnPlace::UNMADE)
                }
                Ok(()) => self.places.set(f, self.instance_of(f)),
                Err(e) => self.errs.add_and_reset(&mut fx, e),
            }
        }
    }

    /// Reads the bodies that others may take in, before anybody asks for them, and waits until all are read.
    fn read_short(&self, w: &mut Worker<'a, C>) {
        let g = self.g;
        /// The others wait for each that was begun, also if this thread leaves it.
        struct Done<'a>(&'a AtomicUsize);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                self.0.fetch_add(1, Release);
            }
        }
        while let Some(b) = self.batches.get(self.next_short.fetch_add(1, Relaxed)) {
            let _done = Done(&self.short_done);
            for f in b.fns() {
                let x = &g.fns[f];
                if !x.has_body() || !x.is_generic() && !g.is_short(f) || x.opaques.is_some() {
                    continue;
                }
                self.keep(w, f, |_| ());
                // Whoever refers to it names the instance itself, see `G::dep_fn`: nobody asks for this number.
                self.places.set(f, FnPlace::instance(0));
            }
        }
        let mut tired = 0;
        while self.short_done.load(Acquire) < self.batches.len() {
            crate::par::wait(&mut tired);
        }
        if !self.errs.none() {
            w.inl = None;
        }
    }

    /// Reads fn `f` and keeps its IR for instances. `and`: what else to do with it.
    fn keep(&self, w: &mut Worker<'a, C>, f: FnId, and: impl FnOnce(&Fx)) {
        let g = self.g;
        let read = self.errs.in_body(&mut w.fx, f, |fx| {
            fx.read_fn(f, BodyForm::Checked);
            and(fx);
        });
        if read.is_some() {
            body_slot(g, f.into()).put(w.fx.b.keep(g));
        }
    }

    /// Batch `i`, by thread `number`.
    fn batch(&self, w: &mut Worker<'a, C>, number: usize, i: usize) {
        let mut b = self.batches[i];
        let alone = self.g.body_order == Order::Alone;
        w.code.begin();
        b.worker = (number + self.g.old.parts.len()) as u32;
        b.begin(&w.code);
        for f in b.fns() {
            if self.g.fns[f].has_body() && !self.definers.contains(&f) {
                if alone {
                    w.fx.anew();
                }
                self.body(w, f, BatchId::at(i as u32));
            }
        }
        b.finish(&w.code);
        self.done.set(i, b);
    }

    /// The body of fn `f`, which is in batch `batch`.
    fn body(&self, w: &mut Worker<'a, C>, f: FnId, batch: BatchId) {
        let (g, errs) = (self.g, self.errs);
        let (generic, opaque) = (g.fns[f].is_generic(), g.fns[f].opaques.is_some());
        let place = |place| self.places.set(f, place);
        if self.only_check && self.is_library && !generic && !opaque {
            self.can_be_called(f);
        }
        if self.only_check && g.win.no != 0 {
            return self.for_all(w, f, opaque);
        }
        if self.only_check {
            errs.in_body(&mut w.fx, f, |fx| fx.read_fn(f, BodyForm::Checked));
            return;
        }
        // Those `read_short` has read.
        if g.short != 0 && generic && !opaque || g.is_short(f) {
            return;
        }
        let idle = self.idle.get(f.row() - g.base.fns.row()).is_some_and(|x| *x);
        if opaque {
            match own_body(g, f, &mut w.fx) {
                Ok(()) if generic => {}
                Ok(()) if idle => place(FnPlace::UNMADE),
                Ok(()) => place(self.instance_of(f)),
                Err(e) if e.msg == fx::opaque::AGAIN => self.put_off(&mut w.fx, f),
                Err(e) => errs.add_of_body(&mut w.fx, f, e),
            }
            return;
        }
        // Checked once, whether anybody calls it or not.
        if generic {
            return self.keep(w, f, |_| ());
        }
        if idle || !self.can_be_called(f) {
            place(FnPlace::UNMADE);
            return self.keep(w, f, |fx| mention::values(g, &fx.b.ir()));
        }
        let Worker { fx, inl, code } = w;
        if let Some(x) = errs.in_body(fx, f, |fx| self.code(fx, inl, code, f, batch)) {
            place(x);
        }
    }

    /// Checks fn `f` of a library of a project, unless a program that needs its code already has. If others may need
    /// its IR they find it: it is not read again, as its closures and constants would be there twice.
    fn for_all(&self, w: &mut Worker<'a, C>, f: FnId, opaque: bool) {
        let (g, errs) = (self.g, self.errs);
        if opaque {
            match own_body(g, f, &mut w.fx) {
                Ok(()) => {}
                Err(e) if e.msg == fx::opaque::AGAIN => self.put_off(&mut w.fx, f),
                Err(e) => errs.add_of_body(&mut w.fx, f, e),
            }
            return;
        }
        let Some(claim) = body_slot(g, f.into()).claim_again() else {
            return;
        };
        // It stays, though most bodies of libraries are never needed: to read the others twice takes longer, a tenth of
        // all in a program that uses most of its libraries. That costs memory, 110 MB for bigtree.
        let read = errs.in_body(&mut w.fx, f, |fx| fx.read_fn(f, BodyForm::Checked));
        if read.is_some() {
            claim.fill(w.fx.b.keep(g));
        }
    }

    /// `callable`, where it may have no end whether they hold. A program that does not call `f` is right then, as rustc
    /// makes only what it needs of one.
    fn can_be_called(&self, f: FnId) -> bool {
        guard(|| self.callable(f)).unwrap_or_else(|mut error| {
            if self.g.main.peek().is_none() {
                error.tok = if error.tok == 0 { self.g.fns[f].sig } else { error.tok };
                self.errs.add(self.g, error);
            }
            false
        })
    }
    /// Do the bounds of fn `f`, which has no parameters, hold? With `for<'a> u8: Tr` they need not: rustc leaves that
    /// to the caller, and derives use it. Then nobody can call the fn, and it has no code.
    fn callable(&self, f: FnId) -> bool {
        let g = self.g;
        let f = &g.fns[f];
        g.bounds.slice(f.b0, f.nb as usize).iter().all(|b| {
            let (tr, args) = g.question(*b);
            if !tr.is_trait() || g.hasp(args) && !g.hasj(args) {
                return true;
            }
            let args = g.subst(args, &[]);
            g.hasv(args) || g.holds(tr, args, 0)
        })
    }
    /// Reads fn `f`, which has no parameters, and makes its code.
    fn code(&self, fx: &mut Fx<'a>, inl: &mut Option<Inl<'a>>, code: &mut C, f: FnId, batch: BatchId) -> FnPlace {
        let g = self.g;
        fx.read_fn(f, BodyForm::Checked);
        // With opaque types it is compiled after all bodies are checked, as an instance.
        if fx.opqs {
            body_slot(g, f.into()).put(fx.b.keep(g));
            g.lates.lock().unwrap().push(f);
            return self.instance_of(f);
        }
        if fx.b.deadb {
            mention::note(g, &fx.b.ir());
        }
        fx.p = 0;
        if *DUMP {
            fx.b.ir().dump(g, g.name(g.fns[f].name));
        }
        code.depth(0);
        if let Some(x) = inl.as_ref().filter(|_| self.spare > 1 && fx.b.gcalls.len() >= 32) {
            self.callees_ahead(&glob::showing(self.seen, || x.wishes(&fx.b.ir())));
        }
        let better = match guard(|| {
            inl.as_mut()
                .and_then(|x| glob::showing(self.seen, || x.top(f.into(), &fx.b.ir())))
        }) {
            // What it calls has a constant without a value: that is for the instance to say.
            Err(e) if e.is_of_run && g.main.peek().is_some() && !g.old.making => {
                *inl = None;
                None
            }
            r => r.unwrap_or_else(|e| std::panic::resume_unwind(Box::new(e))),
        };
        if *DUMP {
            if let Some(k) = &better {
                k.dump(g, "better");
            }
        }
        FnPlace::in_batch(batch, code.func(g, &better.unwrap_or(fx.b.ir()), Some(f) == g.main.peek()).0)
    }

    /// In a program with one large body the other threads make the callees better that it will ask for.
    fn callees_ahead(&self, wishes: &[(CallableBits, Ty)]) {
        if wishes.len() < 32 {
            return;
        }
        let next = AtomicUsize::new(0);
        par(self.spare.min(wishes.len() / 8), |_| {
            let mut x = Inl::new(self.g);
            while let Some(&(f, args)) = wishes.get(next.fetch_add(1, Relaxed)) {
                // An error will come again where it is called.
                let _ = guard(|| glob::showing(self.seen, || x.ahead_of(f, args)));
            }
        });
    }

    fn instance_of(&self, f: FnId) -> FnPlace {
        instance_of(self.g, f)
    }

    /// Asks for what a C library may want of other crates.
    fn exports(&self) {
        let (g, errs) = (self.g, self.errs);
        if self.only_check || !errs.none() {
            return;
        }
        errs.check(g, || {
            for section in link::sections(g).iter() {
                for c in &section.members {
                    ceval::need(g, *c);
                }
            }
        });
        if g.has_static.peek() && errs.none() {
            errs.check(g, || {
                for f in g.far_exports() {
                    match f.get() {
                        Linked::Static(c) => ceval::need(g, c),
                        Linked::Fn(f) => {
                            self.places.set(f, FnPlace::instance(g.instance(f.into(), t::UNIT, 0)));
                            g.lates.lock().unwrap().push(f);
                        }
                    }
                }
            });
        }
    }

    /// Adds the error for a program without a `main`.
    pub fn check_main(&self, o: &opts::Opts) {
        let (g, errs) = (self.g, self.errs);
        let needs_none = o.lib || o.cdylib || g.feat(Feature::NoMain) && g.target.arch == target::Arch::Wasm32;
        if g.main.peek().is_some() || needs_none {
            return;
        }
        if errs.none() {
            errs.list().push(main_missing(g));
        } else if !g.feat(Feature::NoMain) && mac::syntax::first(g).is_none() {
            // Behind an error of syntax rustc does not come to look for it.
            errs.list().push(without_main(g));
        }
    }

    /// Checks that rustc makes last, each only if there are no errors yet. After this opaque types are what is behind
    /// them.
    pub fn check_rest(&self, o: &opts::Opts) {
        let (g, errs) = (self.g, self.errs);
        if errs.none() {
            errs.list().append(&mut g.lasts.lock().unwrap());
        }
        self.check_main(o);
        if g.own_atys().len() != 0 && errs.none() {
            errs.check(g, || g.endless());
        }
        match o.core {
            crate::opts::CoreTells::Faults => eprint!("{}", crate::door::survey::report(g, false)),
            crate::opts::CoreTells::FaultsOfLibrary => eprint!("{}", crate::door::survey::report(g, true)),
            crate::opts::CoreTells::Declared => print!("{}", crate::door::declared::report(g)),
            crate::opts::CoreTells::Counts => eprint!("{}", g.core_tally.told()),
            crate::opts::CoreTells::Nothing | crate::opts::CoreTells::Facts => {}
        }
        show(true);
        if errs.none() {
            errs.check(g, || g.answer_later());
        }
    }

    /// Makes the code of all instances from `first` on. If there are many, up to `most` threads do it.
    pub fn instances(&self, first: &AtomicUsize, most: usize, size: &Size) {
        let g = self.g;
        if self.only_check || !self.errs.none() || g.insts.len() <= g.base.insts as usize {
            return;
        }
        let few = self.workers.lock().unwrap().len() < most;
        let gave_up = instances(g, &self.workers, &g.pbatch, first, few, self.errs);
        if gave_up {
            {
                let mut l = self.workers.lock().unwrap();
                for number in l.len()..most {
                    l.push((number, C::new(size.code(), 1 << 16)));
                }
            }
            instances(g, &self.workers, &g.pbatch, first, false, self.errs);
        }
    }
}

/// The code of `f`, which has no parameters, is made as an instance.
fn instance_of(g: &G, f: FnId) -> FnPlace {
    FnPlace::instance(g.instance(f.into(), g.intern_tuple(&[]), 0))
}

/// Cuts the fns of this crate, up to `nf`, into batches that take about the same time.
fn cut(g: &G, nf: usize) -> Vec<Batch> {
    let mut batches = vec![];
    let f = g.base.fns.row();
    let (mut f0, mut cost) = (f, 0);
    for f in f..nf {
        let b = g.fns[FnId::new(f)].body();
        if b != 0 {
            cost += 40 + g.tok(b).payload();
        }
        if cost > 6000 || f + 1 == nf || b != 0 && g.layout.is_some() {
            batches.push(link::Batch { first_fn: FnId::new(f0), end_fn: FnId::new(f + 1), ..Default::default() });
            f0 = f + 1;
            cost = 0;
        }
    }
    batches
}

/// The error for a program without a `main`.
#[cold]
fn main_missing(g: &G) -> CompileError {
    let r = guard(|| {
        foreign_main(g);
        fail(
            end_of_root(g),
            if g.modules[g.root.peek()].globs != 0 && g.clash(g.root.peek(), lex::s::MAIN, 1) {
                "`main` is ambiguous"
            } else if g.feat(Feature::NoMain) {
                no_main(g)
            } else {
                without_main(g).raise()
            },
        )
    });
    let Err(e) = r;
    e
}

#[cfg(test)]
mod tests {
    use super::Order;

    #[test]
    fn each_seed_has_its_own_order() {
        let mixed = |order: Order| {
            let mut l: Vec<usize> = (0..50).collect();
            order.mix(&mut l);
            l
        };
        let (a, b) = (mixed(Order::Mixed(1)), mixed(Order::Mixed(2)));
        assert!(a != b && a != mixed(Order::Usual) && a == mixed(Order::Mixed(1)));
        let mut all = a.clone();
        all.sort();
        assert_eq!(all, mixed(Order::Usual));
        // Not only a few have moved.
        assert!(a.iter().enumerate().filter(|(i, x)| i == *x).count() < 10);
    }
}

/// Reads the fns that define an opaque type of an alias or an impl. What such a type is must be known before a type
/// with it in a field is used. Returns these fns.
fn read_definers(g: &G, places: &VArr<FnPlace, FnId>, errs: &Errors) -> Vec<FnId> {
    if !g.aliased.load(Relaxed) {
        return vec![];
    }
    let definers: Vec<FnId> = g.own_fns().filter(|f| fx::opaque::defines(g, *f)).collect();
    let mut fx = Fx::new(g);
    for &f in &definers {
        match own_body(g, f, &mut fx) {
            Ok(()) if !g.fns[f].is_generic() => places.set(f, instance_of(g, f)),
            Ok(()) => {}
            Err(e) if e.msg == fx::opaque::AGAIN => {
                fx.anew();
                g.put_off.lock().unwrap().push(f);
            }
            Err(e) => errs.add_and_reset(&mut fx, e),
        }
    }
    if errs.none() {
        errs.check(g, || {
            g.undefined();
            reveal_impls(g);
        });
    }
    for t in g.later.lock().unwrap().iter().filter(|t| g.adt(**t).is_some_and(|a| !a.is_generic())) {
        errs.check(g, || {
            g.layout(*t);
        });
    }
    definers
}
