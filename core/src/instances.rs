//! The bodies that the program needs for certain types: `instances` makes the code of all, `own_body` and `dep_body`
//! read those that come out of order.
use crate::{
    ceval,
    cg::Gen,
    fx,
    fx::Fx,
    glob::{self, *},
    image, inline, ir, lines, link, mention, opt,
    par::par,
    pre,
    report::Errors,
    util::*,
};
use std::collections::HashMap;
use std::sync::atomic::{AtomicUsize, Ordering::*};
use std::sync::Mutex;
use std::thread::ThreadId;
use std::time::Instant;

pub static DUMP: std::sync::LazyLock<bool> = std::sync::LazyLock::new(|| std::env::var_os("DUMP").is_some());

/// Generates code for every requested instance, including those requested while doing so. `next`: the first one that is
/// not done yet. The threads give up once there is work for more of them, if `more` says that there may be; returns
/// whether they did.
pub fn instances<C: Gen>(
    g: &'static G,
    cgs: &Mutex<Vec<(usize, C)>>,
    out: &VArr<link::Batch>,
    next: &AtomicUsize,
    more: bool,
    errs: &Errors,
) -> bool {
    /// The most that a thread takes at once.
    const MOST: usize = 32;
    let (first, next, busy) = (next, Alone(AtomicUsize::new(next.load(Relaxed))), Alone(AtomicUsize::new(0)));
    let (next, busy) = (&next.0, &busy.0);
    let done: Mutex<Vec<(usize, C)>> = Mutex::new(vec![]);
    let n = cgs.lock().unwrap().len();
    let (left, since) = (std::sync::atomic::AtomicBool::new(false), Instant::now());
    par(n, |_| {
        let Some((number, c)) = cgs.lock().unwrap().pop() else {
            return;
        };
        let mut w = Worker { g, c, fx: None, inl: None, own: ir::Own::default() };
        // Only here: this thread may read bodies again, in another go.
        let old = show(true);
        while !g.halt.load(Relaxed) && !left.load(Relaxed) {
            // Announce work before looking for it: idle workers may leave only once nobody can add more.
            busy.fetch_add(1, SeqCst);
            let i = next.load(SeqCst);
            let len = g.insts.len();
            if more && (len > i + 64 || len > i + 8 && since.elapsed().as_micros() > 500) {
                left.store(true, Relaxed);
                break;
            }
            if i < len {
                // Several at a time while there are plenty: most instances are tiny.
                let k = ((len - i) / (2 * n)).clamp(1, MOST);
                if next.compare_exchange(i, i + k, SeqCst, SeqCst).is_ok() {
                    for i in i..i + k {
                        out.set(i, w.batch(i, number, errs));
                    }
                }
                busy.fetch_sub(1, SeqCst);
                continue;
            }
            if busy.fetch_sub(1, SeqCst) == 1 && next.load(SeqCst) >= g.insts.len() {
                break;
            }
            if !errs.none() {
                break;
            }
            std::thread::yield_now();
        }
        show(old);
        pre::loud();
        done.lock().unwrap().push((number, w.c));
    });
    first.store(next.load(Relaxed), Relaxed);
    cgs.lock().unwrap().extend(done.into_inner().unwrap());
    left.into_inner()
}

/// What a thread needs to make the code of instances. The parts for bodies are made when the first one asks for them.
struct Worker<C> {
    g: &'static G,
    c: C,
    /// Reads bodies.
    fx: Option<Fx<'static>>,
    /// Puts bodies into others, `inline.rs`.
    inl: Option<inline::Inl>,
    /// Memory for the IR of one instance, used again for the next.
    own: ir::Own,
}

/// The fn whose body has the code of `f`: itself, or for a closure the fn around it, which may be `NOWN`.
fn fn_around(g: &G, f: u32) -> u32 {
    closure_in(f).map_or(f, |c| g.clos[c as usize].own)
}

/// For `DUMP`.
fn shown_name(g: &G, f: u32) -> &str {
    if closure_in(f).is_some() {
        "closure"
    } else {
        g.name(g.fns[f as usize].name)
    }
}

/// The arguments of an instance as a tuple. `()` is a fn of another crate without parameters, see `plain_fn`.
fn args_of(g: &G, ins: &Instance) -> Ty {
    if ins.args == t::UNIT {
        g.intern_tuple(&[])
    } else {
        ins.args
    }
}

impl<C: Gen> Worker<C> {
    /// Makes the code of instance `i` and says where it is. `number`: of this worker. An error goes to `errs`.
    fn batch(&mut self, i: usize, number: usize, errs: &Errors) -> link::Batch {
        let g = self.g;
        let ins = g.inst_at(i);
        if g.body_order == crate::bodies::Order::Alone {
            self.fx.iter_mut().for_each(Fx::anew);
        }
        g.whose(i as u32);
        if g.lines {
            self.c.apart();
        }
        self.c.begin();
        let mut batch = link::Batch { worker: (number + g.old.parts.len()) as u32, ..Default::default() };
        batch.begin(&self.c);
        let made = guard(|| {
            if ins.f < NBF {
                self.builtin(ins);
            } else {
                self.body(i as u32, ins);
            }
        });
        if let Err(mut e) = made {
            // It read bodies when it failed.
            self.fx = None;
            // A constant that ran and failed is an error only if the program needs this instance: see `G::unsure`.
            let unsure = ceval::ran() && !g.old.making && *g.main != u32::MAX && ins.f >= NBF;
            if unsure && stub(g, ins, &mut self.c, &mut batch) {
                g.blame(&mut e);
                g.unsure.lock().unwrap().push((CodeRef::of_instance(i as u32), e));
                self.inl = None;
            } else {
                batch.end_fn = u32::MAX;
                if e.tok == 0 {
                    e.tok = g.ftok(ins.f);
                }
                errs.add(g, e);
            }
        }
        batch.finish(&self.c);
        batch
    }

    /// The code of a fn that no source has: `F..` below `NBF`.
    fn builtin(&mut self, ins: Instance) {
        let Worker { g, c, fx, .. } = self;
        let g = *g;
        c.depth(ins.depth);
        match ins.f {
            FSIZE..FRT => {
                let fx = fx.get_or_insert_with(|| Fx::new(g));
                let l = g.tuple_of(ins.args);
                let t = l[0];
                match ins.f {
                    FCORO => fx.drop_coro(t),
                    f if f > FCORO => fx.lent_shim(f, t),
                    FSPREAD => fx.spread(l),
                    f if f >= FSHIM => fx.shim(f == FONCE, l),
                    f => fx.with_meta(f, t),
                }
                if *DUMP {
                    fx.b.ir().dump(g, &format!("builtin {}", ins.f));
                }
                c.func(g, &fx.b.ir(), false);
            }
            f if f >= FRT => c.routine(g, f - FRT),
            FDROP => c.glue(g, ins.args),
            FADDR => c.same(g, ins.args),
            FMOVED => c.moved(g, ins.args),
            _ => c.clone_glue(g, ins.args),
        }
    }

    /// The code of instance `i`, a fn or closure with a body. There are three ways, if it is to be optimised:
    ///
    /// 1. `Inl::alone` has it finished, for whoever wants to put it into another too;
    /// 2. the generic body gets its callees and then the arguments: `Inl::flat`, `top`;
    /// 3. if that does not work, the body with its arguments gets callees: `top` alone.
    fn body(&mut self, i: u32, ins: Instance) {
        let Worker { g, c, fx, inl, own } = self;
        let g = *g;
        // Bodies of the library always have all optimisations: those in the image, and with `LIB` those that the
        // program makes the code of, if they gain by it.
        let all = g.opt.has(opt::INLINE) || g.of_image(i);
        let in_lib = || {
            let f = fn_around(g, ins.f);
            f != NOWN && g.in_lib(g.fns[f as usize].module)
        };
        let mut better = all || g.libopt && g.opt.has(opt::LIB) && in_lib();
        if better {
            let x = inl.get_or_insert_with(|| inline::Inl::new(g));
            x.few = !all;
            better = all || x.gains(ins.f);
        }
        let mut inl = inl.as_mut().filter(|_| better);
        if let Some(x) = &mut inl {
            x.inst = i;
        }
        // An image says what its instances depend on.
        let note = |what: u32| {
            if g.old.making && what != 0 {
                g.note_inst(i, what);
            }
        };
        let depends = |lib: u8| {
            if lib & pre::DEPENDS != 0 {
                note(pre::CHECKS);
            }
            if lib & pre::ASKS != 0 {
                note(pre::LAX);
            }
        };
        if let Some(k) = inl.as_mut().and_then(|x| x.alone(ins.f, ins.args)) {
            c.depth(ins.depth);
            depends(k.lib);
            if g.old.making {
                let big = inline::Inl::is_big(k) && k.lib & pre::DEPENDS == 0;
                let is_own = inl.as_ref().is_some_and(|x| x.is_own(ins.f, k));
                note(if big { pre::BIG } else { 0 } | if is_own { pre::OWN } else { 0 });
            }
            if *DUMP {
                k.dump(g, &format!("finished {}", shown_name(g, ins.f)));
            }
            c.func(g, k, false);
            return;
        }

        let (kept, wide) = body_for(g, ins, fx);
        let args = args_of(g, &ins);
        // SAFETY: bodies stay where they are as long as `g`.
        let raw = unsafe { &*kept };
        let b = raw.instance(g, args, own);
        if b.deadb {
            b.required(g);
            if closure_in(ins.f).is_none() && args != t::UNIT {
                mention::endless(g, raw, &b, ins.f);
            }
        }
        depends(b.lib);
        c.depth(ins.depth);
        if *DUMP {
            b.dump(g, &format!("instance {}", shown_name(g, ins.f)));
        }
        let mut tried = false;
        if let Some(x) = inl.as_mut().filter(|_| !wide && !inline::busy(g, &b)) {
            // The same body with its small callees in it. It is for the pass only.
            if let Some(k) = x.flat(ins.f, raw, false).filter(|k| !is_open(g, k, args)) {
                let mut own = ir::Own::default();
                tried = true;
                if let Some(b) = x.top(ins.f, &k.instance(g, args, &mut own)) {
                    depends(b.lib);
                    if *DUMP {
                        b.dump(g, "better");
                    }
                    c.func(g, &b, false);
                    return;
                }
            }
        }
        let better = inl.as_mut().filter(|_| !tried).and_then(|x| x.top(ins.f, &b));
        if let Some(k) = &better {
            depends(k.lib);
            if *DUMP {
                k.dump(g, "better");
            }
        }
        c.func(g, better.as_ref().unwrap_or(&b), ins.f == *g.main);
    }
}

/// The body that instance `ins` has the code of, and whether it is another than the usual one: arguments that have no
/// size need one in which pointers to them have two words.
fn body_for(g: &'static G, ins: Instance, fx: &mut Option<Fx<'static>>) -> (*const ir::Kept, bool) {
    let closure = closure_in(ins.f);
    // A fn pointer to a method of an object: it may have no body.
    if closure.is_none() && g.fns[ins.f as usize].of_trait().is_some() && g.fn_virt(ins.f, ins.args) {
        return (wide_body(g, ins.f, None, fx.get_or_insert_with(|| Fx::new(g))), false);
    }
    let b = if let Some(c) = closure {
        g.clo_ir(c, fx)
    } else if ins.f >= g.base.fns && ins.f < *g.dfn0 {
        g.gbodies.raw_get(ins.f)
    } else {
        // Also one without parameters: read a second time for the pass, its closures and constants would be there
        // twice.
        dep_body(g, ins.f, fx.get_or_insert_with(|| Fx::new(g)))
    };
    let f = fn_around(g, ins.f);
    if f == NOWN || ins.args == t::UNIT {
        return (b, false);
    }
    let l = g.tuple_of(ins.args);
    // SAFETY: as in `Worker::body`.
    if !l.iter().any(|t| g.no_size(*t)) && !is_open(g, unsafe { &*b }, ins.args) {
        return (b, false);
    }
    let w = wide_body(g, f, Some(ins.args), fx.get_or_insert_with(|| Fx::new(g)));
    // SAFETY: the same.
    let open = unsafe { (*w).open };
    if open.iter().any(|t| !g.no_size(g.subst(*t, l))) {
        fail(0, "unsupported: a value that has a size, passed on where another has none");
    }
    let wide = match closure {
        Some(c) => wide_closure(g, c, f, ins.args, fx),
        None => w,
    };
    (wide, true)
}

/// The body of closure `c` in the wide body of `f`. Callers know the first closure: this one must have the same
/// captures.
fn wide_closure(g: &'static G, c: u32, f: u32, args: Ty, fx: &mut Option<Fx<'static>>) -> *const ir::Kept {
    let x = g.clos[c as usize];
    let (wide, kept) = g.wide_clo(f, x.nth, fx);
    let y = g.clos[wide as usize];
    let captures = |c: &Clo| {
        let l = g.tuple_of(args);
        let size = |t: &Ty| {
            let l = g.layout(g.subst(*t, l));
            (l.size, l.lg)
        };
        let types = g.tylist.slice(c.caps as usize, c.ncaps as usize);
        types.iter().map(size).collect::<Vec<_>>()
    };
    // Fields that share their room, too.
    let whole = |c: u32| {
        let t = g.intern(Tk::Closure(c, args));
        let l = g.layout(t);
        let places: Vec<_> = (0..g.clos[c as usize].ncaps).map(|i| g.field_off(t, i)).collect();
        (l.size, l.lg, places)
    };
    if x.kind != y.kind || captures(&x) != captures(&y) || x.at != y.at && whole(c) != whole(wide) {
        fail(x.tok, "unsupported: this closure with a type that has no size");
    }
    kept
}

/// Code for an instance that cannot be made, which only panics: it is linked if nothing ever calls it. False if there
/// is no body to go by.
#[cold]
fn stub<C: Gen>(g: &'static G, ins: Instance, c: &mut C, r: &mut link::Batch) -> bool {
    let b = if ins.f & CLOF != 0 {
        g.clos[(ins.f & !CLOF) as usize].kept
    } else {
        g.gbodies.raw_get(ins.f)
    };
    if (b as usize) < 3 || ins.args != t::UNIT && g.tuple_of(ins.args).iter().any(|t| g.no_size(*t)) {
        return false;
    }
    guard(|| {
        r.begin(c);
        let mut own = ir::Own::default();
        let b = unsafe { &*b }.instance(
            g,
            if ins.args == t::UNIT {
                g.intern_tuple(&[])
            } else {
                ins.args
            },
            &mut own,
        );
        let trap = [ir::Inst { op: ir::op::TRAP, uses: 0, x: 0, ty: 0, a: 0, b: 0 }];
        c.func(
            g,
            &ir::Ir {
                insts: &trap,
                at: &[],
                notes: &lines::NO_NOTES,
                due: &[],
                nodes: &[],
                bigcross: &[],
                hops: &[],
                ncalls: 0,
                ndrops: 0,
                stop: 0,
                deadb: false,
                ..b
            },
            false,
        );
    })
    .is_ok()
}

/// Is one of the associated types that this first body has thin pointers to, unsized with these arguments?
#[inline]
pub fn is_open(g: &G, b: &ir::Kept, args: Ty) -> bool {
    !b.open.is_empty() && {
        let l = g.tuple_of(args);
        b.open.iter().any(|t| g.no_size(g.subst(*t, l)))
    }
}

/// The IR of generic fn `f` for instances with arguments that have no size, see `Fx::wide`. Without `args`: that of a
/// trait's fn, called through a vtable.
#[cold]
#[inline(never)]
pub fn wide_body<'g>(g: &'g G, f: u32, args: Option<Ty>, fx: &mut fx::Fx<'g>) -> *const ir::Kept {
    // Where a generic body passes on an associated type, the argument is only known now.
    if let Some(args) = args {
        for (i, t) in g.tuple_of(args).iter().enumerate() {
            if g.no_size(*t) && (i > 63 || fx.relaxed_of(f as usize) >> i & 1 == 0) {
                fail(0, format!("the size for values of type `{}` cannot be known at compilation time", g.tyname(*t),));
            }
        }
    }
    wide_ir(g, f, args.is_none(), fx)
}

/// The same, when the arguments need no look.
pub fn wide_ir<'g>(g: &'g G, f: u32, thunk: bool, fx: &mut fx::Fx<'g>) -> *const ir::Kept {
    let slot = g
        .wbodies
        .lock()
        .unwrap()
        .entry(if thunk { f | 1 << 31 } else { f })
        .or_default()
        .clone();
    *slot.get_or_init(|| {
        if !thunk {
            if let Some(k) = g.old_ir(pre::WIDEIR, f) {
                return k as usize;
            }
        }
        (fx.wide, fx.thunk) = (true, thunk);
        let k = guard(|| {
            image::within(g, g.fns[f as usize].module, || {
                fx.func(f as usize);
                fx.b.keep(g)
            })
        });
        (fx.wide, fx.thunk) = (false, false);
        match k {
            Ok(k) => k as usize,
            Err(e) => {
                fx.anew();
                std::panic::resume_unwind(Box::new(e))
            }
        }
    }) as *const ir::Kept
}

/// The IR of generic fn `f` of another crate, which is made by whoever asks first. The others wait: that depends on no
/// other body, unless that has opaque types and one of them may have no size. In a circle of these it fails.
pub fn dep_body<'g>(g: &'g G, f: u32, fx: &mut fx::Fx<'g>) -> *const ir::Kept {
    let slot = unsafe { AtomicUsize::from_ptr(g.gbodies.spot(f as usize) as *mut usize) };
    let has_opaque = g.fns[f as usize].opaques != 0;
    let me = std::thread::current().id();
    let mut rounds = 0;
    let reads = |yes: bool| {
        if has_opaque {
            g.reading.lock().unwrap().0.insert(f, yes.then_some(me));
        }
    };
    loop {
        match slot.load(Acquire) {
            0 => {
                if let Some(k) = g.old_ir(pre::FNIR, f) {
                    slot.store(k as usize, Release);
                    return k;
                } else if slot.compare_exchange(0, 1, Acquire, Relaxed).is_ok() {
                    reads(true);
                    let read = guard(|| {
                        image::within(g, g.fns[f as usize].module, || {
                            fx.func(f as usize);
                            fx.publish();
                            fx.b.keep(g)
                        })
                    });
                    reads(false);
                    match read {
                        Ok(k) => {
                            slot.store(k as usize, Release);
                            return k;
                        }
                        Err(e) if e.msg == fx::opaque::AGAIN => {
                            fx.anew();
                            slot.store(0, Release);
                            rounds += 1;
                            let is_nested = g.reading.lock().unwrap().0.values().any(|by| *by == Some(me));
                            if is_nested || rounds > 100 {
                                std::panic::resume_unwind(Box::new(e));
                            }
                            std::thread::yield_now();
                        }
                        Err(e) => {
                            fx.anew();
                            slot.store(2, Release);
                            std::panic::resume_unwind(Box::new(e));
                        }
                    }
                }
            }
            1 if has_opaque => {
                let mut l = g.reading.lock().unwrap();
                let by = l.0.get(&f).copied().flatten();
                if by.is_some_and(|by| waits_for_me(&l, me, by)) {
                    l.1.remove(&me);
                    drop(l);
                    fail(g.fns[f as usize].sig, fx::opaque::LATER);
                }
                l.1.insert(me, f);
                drop(l);
                std::thread::yield_now();
                g.reading.lock().unwrap().1.remove(&me);
            }
            1 => std::thread::yield_now(),
            2 => fail(0, "error in a dependency"),
            p => return p as *const ir::Kept,
        }
    }
}

impl G {
    /// The `n`-th closure of generic fn `f` as its body for arguments without a size has it, which was asked for
    /// before, and its IR. Both may be of an image.
    #[cold]
    #[inline(never)]
    fn wide_clo(&self, f: u32, n: u32, fx: &mut Option<fx::Fx<'static>>) -> (u32, *const ir::Kept) {
        let g: &'static G = unsafe { &*(self as *const G) };
        let now = || g.wclos.lock().unwrap().get(&(f, n)).copied();
        if let Some(c) = now().or_else(|| g.made([pre::WCLO, f, n, 0])) {
            let k = g.clos[c as usize].kept;
            if !k.is_null() {
                return (c, k);
            }
            if let Some(k) = g.old_ir(pre::CLOIR, c) {
                return (c, k);
            }
        }
        // That of the image is not right for this program.
        let slot = g.wbodies.lock().unwrap().entry(f | 3 << 30).or_default().clone();
        slot.get_or_init(|| {
            let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
            fx.wide = true;
            let k = guard(|| {
                image::within(g, g.fns[f as usize].module, || {
                    fx.func(f as usize);
                    fx.b.keep(g)
                })
            });
            fx.wide = false;
            match k {
                Ok(k) => k as usize,
                Err(e) => {
                    fx.anew();
                    std::panic::resume_unwind(Box::new(e))
                }
            }
        });
        let c = now().unwrap();
        (c, g.clos[c as usize].kept)
    }
    /// The IR of closure `c`. If it is from an image, the body it is in has to be read here first.
    pub fn clo_ir(&self, c: u32, fx: &mut Option<fx::Fx<'static>>) -> *const ir::Kept {
        let x = &self.clos[c as usize];
        if c >= self.base.clos || !x.kept.is_null() {
            return x.kept;
        }
        if let Some(k) = self.old_ir(pre::CLOIR, c) {
            return k;
        }
        let g: &'static G = unsafe { &*(self as *const G) };
        if x.own == NOWN && x.nth != NONE {
            ceval::closure(self, x.nth as usize, c as usize);
            return self.clos[c as usize].kept;
        }
        if x.own == NOWN {
            fail(x.tok, "internal compiler error: a closure of a constant of the library is not in its image");
        }
        let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
        dep_body(g, x.own, fx);
        // The body may have been there without being read.
        if self.clos[c as usize].kept.is_null() {
            let slot = g.wbodies.lock().unwrap().entry(x.own | 1 << 30).or_default().clone();
            slot.get_or_init(|| {
                match guard(|| {
                    image::within(g, g.fns[x.own as usize].module, || {
                        fx.func(x.own as usize);
                        fx.b.keep(g)
                    })
                }) {
                    Ok(k) => k as usize,
                    Err(e) => {
                        fx.anew();
                        std::panic::resume_unwind(Box::new(e))
                    }
                }
            });
        }
        self.clos[c as usize].kept
    }
}

/// Has fn `f` of another crate checked, for its opaque types. `G::seen`: not if a fn of this crate has an `impl Trait`
/// as its result for a trait of another one, whose code then may call it.
pub fn seen(g: &G) -> bool {
    g.atys.len() <= g.base.atys as usize
        || !(g.base.fns as usize..g.fns.len()).any(|f| {
            let x = &g.fns[f];
            x.opaques != 0 && x.tr & IMPLF != 0 && g.timpls[(x.tr & !IMPLF) as usize].tr < g.base.traits
        })
}

pub fn ask_body(g: &G, f: u32) {
    let g: &'static G = unsafe { &*(g as *const G) };
    fx::with_kept(g, true, |fx| {
        dep_body(g, f, fx);
    });
}

/// Which thread reads the body of a fn, with `None` once that is done, and for which fn a thread waits.
pub type Reading = (HashMap<u32, Option<ThreadId>>, HashMap<ThreadId, u32>);

/// Does thread `at`, which reads a body, wait for one that `me` reads, in the end?
fn waits_for_me(l: &Reading, me: ThreadId, mut at: ThreadId) -> bool {
    for _ in 0..1000 {
        if at == me {
            return true;
        }
        let Some(Some(Some(next))) = l.1.get(&at).map(|f| l.0.get(f)) else {
            return false;
        };
        at = *next;
    }
    false
}

/// Reads the body of `f` of this crate, which defines opaque types, unless that was done; what waits for these types
/// waits for it. Compiled is it last.
pub fn own_body(g: &'static G, f: u32, fx: &mut fx::Fx) -> Result<(), CompileError> {
    own_body_again(g, f, fx, 0)
}

fn own_body_again(g: &'static G, f: u32, fx: &mut fx::Fx, rounds: u32) -> Result<(), CompileError> {
    let me = std::thread::current().id();
    loop {
        let mut l = g.reading.lock().unwrap();
        let at = match l.0.get(&f) {
            None => {
                l.0.insert(f, Some(me));
                l.1.remove(&me);
                break;
            }
            Some(None) => {
                l.1.remove(&me);
                return Ok(());
            }
            Some(Some(t)) => *t,
        };
        if waits_for_me(&l, me, at) {
            l.1.remove(&me);
            drop(l);
            return guard(|| fail(g.fns[f as usize].sig, fx::opaque::LATER));
        }
        l.1.insert(me, f);
        drop(l);
        std::thread::yield_now();
    }
    let r = guard(|| {
        fx.func(f as usize);
        fx.publish();
        g.gbodies.set(f as usize, fx.b.keep(g));
        if g.fns[f as usize].np == 0 {
            g.lates.lock().unwrap().push(f);
        }
    });
    {
        let mut l = g.reading.lock().unwrap();
        if r.is_ok() {
            l.0.insert(f, None);
        } else {
            l.0.remove(&f);
            // The others go on with what this body has told, and it with what they tell then.
            let is_again = r.as_ref().is_err_and(|e| e.msg == fx::opaque::AGAIN);
            if is_again && rounds < 100 && !l.0.values().any(|by| *by == Some(me)) {
                drop(l);
                fx.anew();
                std::thread::yield_now();
                return own_body_again(g, f, fx, rounds + 1);
            }
        }
    }
    r.map_err(|mut e| {
        if e.tok == 0 {
            e.tok = fx.lost(f as u32);
        }
        e
    })
}

/// Sees to it that `AType::hid` is there for opaque type `it` of this crate, for a constant or the size of a type.
#[cold]
pub fn ask_own(g: &G, it: u32) {
    let g: &'static G = unsafe { &*(g as *const G) };
    let x = g.atys[it as usize];
    // Of another crate: only what a constant defines, the fns are asked in `reveal`.
    if x.hid != 0 || it < g.base.atys && x.tr & !OPAQUE != fx::opaque::NOFN {
        return;
    }
    if !*g.sigs && x.tr & !OPAQUE == fx::opaque::NOFN {
        return;
    }
    let _none = pre::Reading::none();
    let gen = glob::GENERIC.replace(false);
    let f = x.tr & !OPAQUE;
    let r = if f != fx::opaque::NOFN {
        crate::layouts::apart(|| image::within(g, *g.root, || own_body(g, f, &mut fx::Fx::new(g))))
    } else {
        let c = g.kdefs.lock().unwrap().iter().find(|x| x.1 == it).map(|x| x.0);
        guard(|| {
            if let Some(c) = c {
                if g.consts[c as usize].np == 0 {
                    ceval::eval(g, c as usize);
                } else {
                    ceval::build(g, c as usize);
                }
            }
        })
    };
    glob::GENERIC.set(gen);
    if let Err(e) = r {
        std::panic::resume_unwind(Box::new(e));
    }
    if f != fx::opaque::NOFN && g.atys[it as usize].hid == 0 {
        same_opaque(g, it);
    }
}

/// A signature that a constant needs early is read again later, and then has other opaque types: `it` is what the one
/// at the same place is.
#[cold]
fn same_opaque(g: &G, it: u32) {
    let tok = g.atys[it as usize].tok;
    let known = (g.base.atys as usize..g.atys.len())
        .map(|i| &g.atys[i])
        .find(|x| x.tok == tok && x.tr & OPAQUE != 0 && x.hid != 0)
        .map(|x| x.hid);
    if let Some(hid) = known {
        g.atys.at(it as usize).hid = hid;
    }
}
