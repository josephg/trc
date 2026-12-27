//! The bodies that the program needs for certain types: `instances` makes the code of all, `own_body` and `dep_body`
//! read those that come out of order.
use crate::{
    ceval,
    cg::{Gen, RelocTarget},
    fx,
    fx::Fx,
    glob::{self, CodeRef, *},
    image, inline, ir, lines, link, mention, opt,
    par::{self, par},
    pre,
    report::Errors,
    util::*,
    waits::{self, Filled, Slot},
};
use std::collections::{hash_map::Entry, HashSet};
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, AtomicUsize, Ordering::*};
use std::sync::{Condvar, Mutex};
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
                let mixed = matches!(g.body_order, crate::bodies::Order::Mixed(_));
                let k = if mixed {
                    len - i
                } else {
                    ((len - i) / (2 * n)).clamp(1, MOST)
                };
                if next.compare_exchange(i, i + k, SeqCst, SeqCst).is_ok() {
                    if mixed {
                        let mut l: Vec<usize> = (i..i + k).collect();
                        g.body_order.mix(&mut l);
                        l.into_iter().for_each(|i| out.set(i, w.batch(i, number, errs)));
                    } else {
                        (i..i + k).for_each(|i| out.set(i, w.batch(i, number, errs)));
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

/// In `G::calls`: this is an object, and not an instance.
const OBJECT: u32 = 1 << 31;
/// A program of a project: makes the code of all that `roots` lead to, unless some program has made it. What it needs
/// is sealed when this is done. Whoever has nothing to do helps.
pub fn reach<C: Gen + 'static>(g: &'static G, roots: &[CodeRef], threads: usize, errs: &Errors) {
    const SEEN: [usize; 2] = [1 << 26, 1 << 24];
    let seen = SEEN.map(|n| crate::util::lend(n) as usize);
    let is_new = |set: usize, i: u32| {
        let at = unsafe { std::sync::atomic::AtomicU8::from_ptr((seen[set] as *mut u8).add(i as usize)) };
        at.load(Relaxed) == 0 && at.swap(1, Relaxed) == 0
    };
    // Instances to look at; how many are waiting there or being looked at.
    let (todo, open) = (Mutex::new(vec![]), AtomicUsize::new(0));
    // Those who have nothing to do sleep here for a moment.
    let more = Condvar::new();
    let wanted = AtomicBool::new(false);
    let add = |l: Vec<u32>| {
        if !l.is_empty() {
            open.fetch_add(l.len(), SeqCst);
            todo.lock().unwrap().extend(l);
            more.notify_one();
            par::call(&wanted);
        }
    };
    // Those that this program can use in place of `calls`, objects followed. New ones only.
    let follow = |calls: &[u32], new: &mut Vec<u32>| {
        let mut objects = vec![];
        let instance = |i: u32, new: &mut Vec<u32>| {
            let i = if i < g.base.insts && g.unfit(i) {
                g.again(i, 0)
            } else {
                i
            };
            if is_new(0, i) {
                new.push(i);
            }
        };
        for x in calls {
            if x & OBJECT == 0 {
                instance(*x, new);
            } else if is_new(1, x & !OBJECT) {
                objects.push(x & !OBJECT);
            }
        }
        while let Some(o) = objects.pop() {
            let code = if o < g.base.objs {
                g.old_code(o as usize)
            } else {
                match g.objcode.raw_get(o) {
                    0 => CodeRef::NONE,
                    b => CodeRef::from_bits(b.wrapping_sub(1)),
                }
            };
            if let Some(i) = instance_behind(g, code) {
                instance(i, new);
            }
            objects.extend(g.ob(o as usize).relocs.iter().map(|r| r.1).filter(|o| is_new(1, *o)));
        }
    };
    let mut first = vec![];
    let l: Vec<u32> = roots.iter().filter_map(|r| instance_behind(g, *r)).collect();
    follow(&l, &mut first);
    g.body_order.mix(&mut first);
    add(first);
    let used: Mutex<Vec<usize>> = Mutex::new(vec![]);
    let work = |me: usize| {
        let mut tired = 0;
        // The place of its buffer, once there is something in it.
        let (mut w, mut place): (Option<Worker<C>>, Option<usize>) = (None, None);
        let buffer = || C::new(64 << 20, 1 << 12);
        let seal = |w: &mut Option<Worker<C>>, place: &mut Option<usize>| {
            if let (Some(w), Some(p)) = (w, place.take()) {
                g.codes.seal(p, std::mem::replace(&mut w.c, buffer()));
            }
        };
        let old = show(true);
        let (mut own, mut wait, mut places): (Vec<u32>, Vec<u32>, HashSet<usize>) = Default::default();
        while errs.none() && !g.halt.load(Relaxed) {
            let Some(i) = own.pop().or_else(|| {
                let mut l = todo.lock().unwrap();
                let n = (l.len() / (2 * threads)).clamp(1, 32).min(l.len());
                let at = l.len() - n;
                own.extend(l.drain(at..));
                own.pop()
            }) else {
                // Others may be waiting for what is here, and this one may have to wait for them.
                seal(&mut w, &mut place);
                own.append(&mut wait);
                if !own.is_empty() {
                    // Another program makes these.
                    par::wait(&mut tired);
                    continue;
                }
                if open.load(SeqCst) == 0 {
                    more.notify_all();
                    break;
                }
                let l = todo.lock().unwrap();
                if !l.is_empty() {
                    continue;
                }
                let (l, slept) = more.wait_timeout(l, std::time::Duration::from_micros(200)).unwrap();
                // Then it is of more use elsewhere. The one who has begun this stays.
                if me != 0 && slept.timed_out() && l.is_empty() {
                    break;
                }
                continue;
            };
            let m = g.made.spot(i as usize);
            let state = unsafe { AtomicU32::from_ptr(&raw mut (*m).state) };
            if i < g.base.insts {
                // Of the image, whose code is there.
                let b = g.pbatch[i as usize];
                let calls = calls_of(g, &g.codes.all::<C>()[b.worker as usize], &b);
                let mut new = vec![];
                follow(&calls, &mut new);
                add(new);
                open.fetch_sub(1, SeqCst);
                continue;
            }
            match state.compare_exchange(0, 1, SeqCst, SeqCst) {
                Ok(_) => {
                    let x = w.get_or_insert_with(|| Worker {
                        g,
                        c: buffer(),
                        fx: None,
                        inl: None,
                        own: ir::Own::default(),
                    });
                    let p = *place.get_or_insert_with(|| g.codes.place());
                    let b = x.batch(i as usize, p - g.old.parts.len(), errs);
                    g.pbatch.put(i as usize, b);
                    let calls = if b.end_fn == u32::MAX {
                        vec![]
                    } else {
                        calls_of(g, &x.c, &b)
                    };
                    let first = g.calls.extend(&calls);
                    unsafe {
                        (&raw mut (*m).first).write(first);
                        (&raw mut (*m).n).write(calls.len() as u32);
                    }
                    state.store(2, SeqCst);
                    // Not too much in one piece: other programs wait for it.
                    if x.c.code().n > 256 << 10 {
                        seal(&mut w, &mut place);
                    }
                }
                Err(1) => {
                    wait.push(i);
                    continue;
                }
                Err(_) => {}
            }
            places.insert(g.pbatch[i as usize].worker as usize);
            let (first, n) = unsafe { ((*m).first, (*m).n) };
            let mut new = vec![];
            follow(g.calls.slice(first as usize, n as usize), &mut new);
            g.body_order.mix(&mut new);
            // Some for others, if they have nothing.
            if new.len() > 1 && todo.lock().unwrap().is_empty() {
                add(new.split_off(1));
            }
            open.fetch_add(new.len(), SeqCst);
            own.extend(new);
            open.fetch_sub(1, SeqCst);
        }
        seal(&mut w, &mut place);
        show(old);
        pre::loud();
        used.lock().unwrap().extend(places);
    };
    par::crowd(threads, work, &wanted);
    for (p, n) in seen.into_iter().zip(SEEN) {
        crate::util::hand_back(p as *mut u8, n);
    }
    if errs.none() {
        for p in used.into_inner().unwrap() {
            let mut n = 0;
            while !g.codes.is_sealed(p) {
                par::wait(&mut n);
            }
        }
    }
}
/// The instance that `code` is, or the one of the plain fn that it names, if that has a body in this program.
fn instance_behind(g: &G, code: CodeRef) -> Option<u32> {
    if let Some(i) = code.as_instance() {
        return Some(i);
    }
    let mut f = code.as_fn()?;
    if g.fns[f as usize].body == 0 {
        f = g.meant(f).unwrap_or(f);
    }
    (g.fns[f as usize].body != 0).then(|| g.instance(f, t::UNIT, 0))
}
/// What the code of batch `b` refers to. Declared fns are kept as they are: what they lead to is for each program to
/// say.
fn calls_of<C: Gen>(g: &G, c: &C, b: &link::Batch) -> Vec<u32> {
    let mut l = vec![];
    let code = |x: CodeRef, l: &mut Vec<u32>| match x.as_instance() {
        Some(i) => l.push(i),
        // A declaration stands for itself, as an object that has its code.
        None => l.extend(x.as_fn().map(|_| OBJECT | g.fn_obj(x))),
    };
    for r in &c.relocs()[b.first_reloc as usize..b.end_reloc as usize] {
        match r.refers_to() {
            RelocTarget::Code(x) | RelocTarget::Address(x) => code(x, &mut l),
            RelocTarget::Object(o) => l.push(OBJECT | o as u32),
            RelocTarget::Routine(_) => {}
        }
    }
    if g.unwind {
        c.unw().refs(b).into_iter().for_each(|x| code(x, &mut l));
    }
    l.sort_unstable();
    l.dedup();
    l
}

/// The code of the library is the first in the list of buffers; an empty one behind it ends that, for those who go over
/// it.
pub fn first_codes<C: Gen>(g: &G) {
    for p in &g.old.parts {
        g.codes.seal(g.codes.place(), C::old(&p.raw));
    }
    g.codes.seal(g.codes.place(), C::new(1 << 16, 1 << 12));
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
        // What the image of the library has, or would have, is for any processor, whatever that of the program is.
        c.for_any(!g.old.making && g.of_image(i) && in_lib());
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
                let big = inline::Inl::is_big(g, ins.f, k) && k.lib & pre::DEPENDS == 0;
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
        let b = kept.instance(g, args, own);
        if b.deadb {
            b.required(g);
            if closure_in(ins.f).is_none() && args != t::UNIT {
                mention::endless(g, kept, &b, ins.f);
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
            if let Some(k) = x.flat(ins.f, kept, false).filter(|k| !is_open(g, k, args)) {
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
fn body_for(g: &'static G, ins: Instance, fx: &mut Option<Fx<'static>>) -> (&'static ir::Kept, bool) {
    let closure = closure_in(ins.f);
    // A fn pointer to a method of an object: it may have no body.
    if closure.is_none() && g.fns[ins.f as usize].of_trait().is_some() && g.fn_virt(ins.f, ins.args) {
        return (wide_body(g, ins.f, None, fx.get_or_insert_with(|| Fx::new(g))), false);
    }
    let b = if let Some(c) = closure {
        g.clo_ir(c, fx).unwrap_or_else(|| {
            let x = &g.clos[c as usize];
            let who = crate::project::other_owner(g, x.own as usize).unwrap_or(g);
            let name = |f: u32| {
                if f == NOWN {
                    "-".to_string()
                } else {
                    g.name(g.fns[f as usize].name).to_string()
                }
            };
            eprintln!(
                "DIAG closure {c} (image has {}) of fn {} {} nth {} sibling {} konst {} up {}; g win {} mask \
                {:#x} base.clos {}; owner win {} mask {:#x} loud {}/{}; the body is there: {}, opaques {}, np {}, \
                body {} derived {}; owner old_ir fn {} clo {}; g old_ir fn {} clo {}",
                c < g.base.clos,
                x.own,
                name(x.own),
                x.nth,
                x.sibling,
                x.konst,
                x.up,
                g.win.no,
                g.old.mask.load(std::sync::atomic::Ordering::Relaxed),
                g.base.clos,
                who.win.no,
                who.old.mask.load(std::sync::atomic::Ordering::Relaxed),
                g.loud,
                who.loud,
                g.body(x.own).is_some(),
                g.fns[x.own as usize].opaques,
                g.fns[x.own as usize].np,
                g.fns[x.own as usize].body,
                g.fns[x.own as usize].derived(),
                who.old_ir(pre::FNIR, x.own).is_some(),
                who.old_ir(pre::CLOIR, c).is_some(),
                g.old_ir(pre::FNIR, x.own).is_some(),
                g.old_ir(pre::CLOIR, c).is_some()
            );
            let l: Vec<_> = (0..g.clos.len() as u32)
                .filter(|i| g.clos[*i as usize].own == x.own)
                .map(|i| (i, g.clos[i as usize].nth, g.clos[i as usize].tok, g.clo_kept(i).is_some()))
                .collect();
            eprintln!("DIAG its tok {}; all closures of that fn (number, nth, tok, has IR): {l:?}", x.tok);
            panic!("a closure that is called has IR")
        })
    } else if g.win.no == 0 && ins.f >= g.base.fns && ins.f < *g.dfn0 {
        g.body(ins.f).expect("the bodies of this crate have been read")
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
    if !l.iter().any(|t| g.no_size(*t)) && !is_open(g, b, ins.args) {
        return (b, false);
    }
    let w = wide_body(g, f, Some(ins.args), fx.get_or_insert_with(|| Fx::new(g)));
    if w.open.iter().any(|t| !g.no_size(g.subst(*t, l))) {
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
fn wide_closure(g: &'static G, c: u32, f: u32, args: Ty, fx: &mut Option<Fx<'static>>) -> &'static ir::Kept {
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
        g.clo_kept(ins.f & !CLOF)
    } else {
        g.body(ins.f)
    };
    let Some(b) = b else { return false };
    if ins.args != t::UNIT && g.tuple_of(ins.args).iter().any(|t| g.no_size(*t)) {
        return false;
    }
    guard(|| {
        r.begin(c);
        let mut own = ir::Own::default();
        let b = b.instance(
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
pub fn wide_body<'g>(g: &'g G, f: u32, args: Option<Ty>, fx: &mut fx::Fx<'g>) -> &'static ir::Kept {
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
pub fn wide_ir<'g>(g: &'g G, f: u32, thunk: bool, fx: &mut fx::Fx<'g>) -> &'static ir::Kept {
    let slot = g
        .wbodies
        .lock()
        .unwrap()
        .entry(if thunk { f | 1 << 31 } else { f })
        .or_default()
        .clone();
    if let (None, Some(owner)) = (slot.now(), crate::project::other_owner(g, f as usize)) {
        return image::at_home(|| fx::with_kept(owner, true, |fx| wide_ir(owner, f, thunk, fx)));
    }
    filled(
        g,
        f,
        slot.get(false, || {
            if !thunk {
                if let Some(k) = g.old_ir(pre::WIDEIR, f) {
                    return k;
                }
            }
            (fx.wide, fx.thunk) = (true, thunk);
            let k = read_as_there(g, f, fx, false);
            (fx.wide, fx.thunk) = (false, false);
            unless_error(k, fx)
        }),
    )
}

/// The message of an error that somebody else tells.
pub const ELSEWHERE: &str = "error in a dependency";
/// What a slot for the body of fn `f` has.
fn filled(g: &G, f: u32, r: Filled<ir::Kept>) -> &'static ir::Kept {
    match r {
        Filled::There(k) => k,
        Filled::Failed => fail(0, ELSEWHERE),
        // Its constants or opaque types are made of themselves.
        Filled::Circle => fail(g.fns[f as usize].sig, fx::opaque::LATER),
    }
}

/// Reads the body of fn `f` as one of the crate that it is of.
fn read_as_there<'g>(g: &'g G, f: u32, fx: &mut fx::Fx<'g>, publish: bool) -> Result<&'static ir::Kept, CompileError> {
    guard(|| {
        image::within(g, g.fns[f as usize].module, || {
            fx.func(f as usize);
            if publish {
                fx.publish();
            }
            fx.b.keep(g)
        })
    })
}

fn unless_error(r: Result<&'static ir::Kept, CompileError>, fx: &mut fx::Fx) -> &'static ir::Kept {
    match r {
        Ok(k) => k,
        Err(e) => {
            fx.anew();
            std::panic::resume_unwind(Box::new(e))
        }
    }
}

/// Where the IR of fn `f` goes, if whoever asks first makes it.
pub fn body_slot(g: &G, f: u32) -> &Slot<ir::Kept> {
    // SAFETY: `g` stays, and the word is there as long as it, 0 at first. Nobody else reads or writes `gbodies`.
    unsafe { Slot::at(g.gbodies.spot(f as usize)) }
}

/// The IR of generic fn `f` of another crate, which is made by whoever asks first. The others wait.
pub fn dep_body<'g>(g: &'g G, f: u32, fx: &mut fx::Fx<'g>) -> &'static ir::Kept {
    let slot = body_slot(g, f);
    // One of another crate of a project is read as that crate does, which checks it: nobody will do that later. The
    // same for the library: what is made for a body, such as the constants in it, belongs to the crate that reads it.
    if g.win.no != 0 {
        if let Some(k) = slot.now() {
            return k;
        }
        if let Some(owner) = crate::project::other_owner(g, f as usize) {
            // What is wrong in it is for that crate to tell.
            let read = guard(|| image::at_home(|| fx::with_kept(owner, true, |fx| dep_body(owner, f, fx))));
            return read.unwrap_or_else(|_| fail(0, ELSEWHERE));
        }
        // One with hidden types is read as its own crate does, so that these are the same for all.
        if g.fns[f as usize].opaques != 0 {
            let g: &'static G = unsafe { &*(g as *const G) };
            let fx: &mut fx::Fx<'static> = unsafe { std::mem::transmute(&mut *fx) };
            if let Err(e) = own_body(g, f, fx) {
                fx.anew();
                std::panic::resume_unwind(Box::new(e));
            }
            return g.body(f).expect("it was just read");
        }
    }
    let make = || match g.old_ir(pre::FNIR, f) {
        Some(k) => k,
        None => unless_error(read_as_there(g, f, fx, true), fx),
    };
    filled(g, f, slot.get(true, make))
}

impl G {
    /// The `n`-th closure of generic fn `f` as its body for arguments without a size has it, which was asked for
    /// before, and its IR. Both may be of an image.
    #[cold]
    #[inline(never)]
    fn wide_clo(&self, f: u32, n: u32, fx: &mut Option<fx::Fx<'static>>) -> (u32, &'static ir::Kept) {
        let g: &'static G = unsafe { &*(self as *const G) };
        let now = || g.wclos.lock().unwrap().get(&(f, n)).copied();
        if let Some(c) = now().or_else(|| g.made([pre::WCLO, f, n, 0])) {
            if let Some(k) = g.clo_kept(c).or_else(|| g.old_ir(pre::CLOIR, c)) {
                return (c, k);
            }
        }
        if let Some(owner) = crate::project::other_owner(g, f as usize) {
            return image::at_home(|| owner.wide_clo(f, n, &mut None));
        }
        // That of the image is not right for this program.
        let slot = g.wbodies.lock().unwrap().entry(f | 3 << 30).or_default().clone();
        filled(
            g,
            f,
            slot.get(false, || {
                let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
                fx.wide = true;
                let k = read_as_there(g, f, fx, false);
                fx.wide = false;
                unless_error(k, fx)
            }),
        );
        let c = now().unwrap();
        (c, g.clo_kept(c).expect("the body that it is in was just read"))
    }
    /// The IR of fn `f`, if it is there.
    pub fn body(&self, f: u32) -> Option<&'static ir::Kept> {
        body_slot(self, f).now()
    }
    /// The `n`-th closure of fn `f` as its first body has it, if that has been read.
    pub fn nth_closure(&self, f: u32, n: u32) -> Option<u32> {
        // What an image has does not change. Those that are made now are not looked through: others fill them in.
        let of_image =
            || (0..self.base.clos).find(|c| (self.clos[*c as usize].own, self.clos[*c as usize].nth) == (f, n));
        let now = self.first_clos.lock().unwrap().get(&(f, n)).copied();
        now.or_else(of_image)
    }
    /// The IR of closure `c`, if it is there. Another thread may just be telling it: `set_clo_kept`.
    pub fn clo_kept(&self, c: u32) -> Option<&'static ir::Kept> {
        // SAFETY: it has nothing but what `set_clo_kept` was given.
        unsafe { self.kept_of(c).load(Acquire).as_ref() }
    }
    pub fn set_clo_kept(&self, c: u32, k: &'static ir::Kept) {
        self.kept_of(c).store(std::ptr::from_ref(k).cast_mut(), Release);
    }
    fn kept_of(&self, c: u32) -> &AtomicPtr<ir::Kept> {
        // SAFETY: the row stays where it is, and its field is only written here once there are several threads.
        unsafe { AtomicPtr::from_ptr(&raw mut (*self.clos.spot(c as usize)).kept as *mut *mut ir::Kept) }
    }
    /// The IR of closure `c`. If it is from an image, the body it is in has to be read here first.
    pub fn clo_ir(&self, c: u32, fx: &mut Option<fx::Fx<'static>>) -> Option<&'static ir::Kept> {
        let x = &self.clos[c as usize];
        let kept = self.clo_kept(c);
        if c >= self.base.clos || kept.is_some() {
            return kept;
        }
        if let Some(k) = self.old_ir(pre::CLOIR, c) {
            return Some(k);
        }
        let g: &'static G = unsafe { &*(self as *const G) };
        if x.own == NOWN && x.nth != NONE {
            ceval::closure(self, ConstId::at(x.nth), c as usize);
            return self.clo_kept(c);
        }
        if x.own == NOWN {
            fail(x.tok, "internal compiler error: a closure of a constant of the library is not in its image");
        }
        if let Some(owner) = crate::project::other_owner(g, x.own as usize) {
            return image::at_home(|| owner.clo_ir(c, &mut None));
        }
        let fx = fx.get_or_insert_with(|| fx::Fx::new(g));
        dep_body(g, x.own, fx);
        // The body may have been there without being read.
        if self.clo_kept(c).is_none() {
            let slot = g.wbodies.lock().unwrap().entry(x.own | 1 << 30).or_default().clone();
            filled(g, x.own, slot.get(false, || unless_error(read_as_there(g, x.own, fx, false), fx)));
        }
        self.clo_kept(c)
    }
}

/// Has fn `f` of another crate checked, for its opaque types. `G::seen`: not if a fn of this crate has an `impl Trait`
/// as its result for a trait of another one, whose code then may call it.
pub fn seen(g: &G) -> bool {
    g.atys.len() <= g.base.atys as usize
        || !(g.base.fns as usize..g.fns.len()).any(|f| {
            let x = &g.fns[f];
            x.opaques != 0 && x.home.is_impl() && g.timpls[x.home.expect_impl() as usize].tr < g.base.traits
        })
}

pub fn ask_body(g: &G, f: u32) {
    let g: &'static G = unsafe { &*(g as *const G) };
    fx::with_kept(g, true, |fx| {
        dep_body(g, f, fx);
    });
}

/// Reads the body of `f` of this crate, which defines opaque types, unless that was done; what waits for these types
/// waits for it. Compiled is it last.
pub fn own_body(g: &'static G, f: u32, fx: &mut fx::Fx) -> Result<(), CompileError> {
    // No address is odd.
    let what = (f as usize) << 1 | 1;
    let reader = || g.reading.lock().unwrap().get(&f).copied();
    loop {
        match g.reading.lock().unwrap().entry(f) {
            Entry::Vacant(e) => {
                e.insert(Some(waits::me()));
                break;
            }
            Entry::Occupied(e) if e.get().is_none() => return Ok(()),
            Entry::Occupied(_) => {}
        }
        if waits::wait(what, || reader().flatten()).is_err() {
            return guard(|| fail(g.fns[f as usize].sig, fx::opaque::LATER));
        }
    }
    let r = guard(|| {
        crate::jitter::point("own body");
        let mut read = || {
            fx.func(f as usize);
            fx.publish();
            fx.b.keep(g)
        };
        let k = if f < g.base.fns {
            image::within(g, g.fns[f as usize].module, read)
        } else {
            read()
        };
        body_slot(g, f).put(k);
        if g.fns[f as usize].np == 0 && f >= g.base.fns {
            g.lates.lock().unwrap().push(f);
        }
    });
    if r.is_ok() {
        g.reading.lock().unwrap().insert(f, None);
    } else {
        g.reading.lock().unwrap().remove(&f);
    }
    waits::made(what);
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
    if g.hid_of(it) != 0 || it < g.base.atys && x.of.get() != Giver::Alias {
        return;
    }
    if !*g.sigs && x.of.get() == Giver::Alias {
        return;
    }
    let _none = pre::Reading::none();
    let gen = glob::GENERIC.replace(false);
    let f = x.of.as_fn();
    let r = if let Some(f) = f {
        // One that was made before: each new one takes room for expansions of macros.
        fx::with_kept(g, true, |fx| {
            let r = crate::layouts::apart(|| image::within(g, *g.root, || own_body(g, f, fx)));
            if r.is_err() {
                fx.anew();
            }
            r
        })
    } else {
        let c = g.kdefs.lock().unwrap().iter().find(|x| x.1 == it).map(|x| x.0);
        guard(|| {
            if let Some(c) = c {
                if g.consts[c].np == 0 {
                    ceval::eval(g, c);
                } else {
                    ceval::build(g, c);
                }
            }
        })
    };
    glob::GENERIC.set(gen);
    if let Err(e) = r {
        std::panic::resume_unwind(Box::new(e));
    }
    if f.is_some() && g.hid_of(it) == 0 {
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
        .find(|x| x.tok == tok && x.of.is_opaque() && x.hid != 0)
        .map(|x| (x.hid, x.end));
    if let Some((hid, end)) = known {
        g.set_end(it, end);
        g.set_hid(it, hid);
    }
}
