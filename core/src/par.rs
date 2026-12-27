//! Worker threads that live as long as the process. A compilation has about six parallel phases of a millisecond or
//! less, and starting eight threads takes a tenth of one; waking them a quarter of that.
use crate::waits::Patience;
use std::any::Any;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicUsize, Ordering::*};
use std::sync::{Condvar, Mutex};
use std::thread::{current, park, Builder, Thread};

struct Job<'a> {
    run: &'a (dyn Fn(usize) + Sync),
    left: AtomicUsize,
    main: Thread,
    panic: Mutex<Option<Box<dyn Any + Send>>>,
}
/// What worker `i` should do, if anything; its handle once it runs.
#[repr(align(128))]
struct Seat {
    job: AtomicPtr<Job<'static>>,
    thread: AtomicPtr<Thread>,
}
const MAX: usize = 256;
static SEATS: [Seat; MAX] =
    [const { Seat { job: AtomicPtr::new(null_mut()), thread: AtomicPtr::new(null_mut()) } }; MAX];
/// How many workers exist or are being started, with the caller as number 0.
static SIZE: AtomicUsize = AtomicUsize::new(1);

/// Below this address the stack of this thread is nearly full.
pub fn low(size: usize) -> usize {
    thread_local!(static LOW: std::cell::Cell<usize> = const { std::cell::Cell::new(0) });
    if size != 0 {
        LOW.set(here() - size + (24 << 20));
    }
    LOW.get()
}
/// About where the stack ends now.
#[inline(always)]
pub fn here() -> usize {
    let x = 0u8;
    &raw const x as usize
}
/// The system gives no more threads now: all goes on with those that there are, as each piece of work is done by the
/// caller if nobody else takes it. Said once, as it explains why a build is slow.
#[cold]
fn is_short_of_threads(e: std::io::Error) {
    static SAID: std::sync::Once = std::sync::Once::new();
    SAID.call_once(|| eprintln!("note: cannot start another thread, so there are fewer at work: {e}"));
}
/// Starts worker `i`, which starts numbers `2 i` and `2 i + 1` below `n`: the caller has better things to do.
fn spawn(i: usize, n: usize) {
    let r = Builder::new().stack_size(64 << 20).spawn(move || {
        low(64 << 20);
        for c in 2 * i..(2 * i + 2).min(n) {
            spawn(c, n);
        }
        work(&SEATS[i], i)
    });
    if let Err(e) = r {
        is_short_of_threads(e);
    }
}
fn work(seat: &'static Seat, i: usize) -> ! {
    let mut me = current(); // for good: this never returns
                            // `SeqCst` here and in `par`: either that sees the handle and wakes us, or we see its job.
    seat.thread.store(&mut me, SeqCst);
    loop {
        let job = seat.job.swap(null_mut(), SeqCst);
        if job.is_null() {
            park();
            continue;
        }
        // Whoever has taken it from the seat does it, and the job is there until `left` says that all are done.
        let job = unsafe { &*job };
        if let Err(e) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (job.run)(i))) {
            *job.panic.lock().unwrap() = Some(e);
        }
        let main = job.main.clone();
        if job.left.fetch_sub(1, AcqRel) == 1 {
            main.unpark();
        }
    }
}
/// Makes sure that there are workers for `n` threads. Does not wait for them.
pub fn start(n: usize) {
    if IS_POOLED.get() {
        return;
    }
    let n = n.min(MAX);
    let old = SIZE.load(Relaxed);
    if n <= old {
        return;
    }
    SIZE.store(n, Relaxed);
    if old == 1 {
        spawn(1, n);
    } else {
        for i in old..n {
            spawn(i, 0);
        }
    }
}
/// In a process just forked: the workers are those of the other one.
pub fn forked() {
    SIZE.store(1, Relaxed);
    for s in &SEATS {
        s.job.store(null_mut(), Relaxed);
        s.thread.store(null_mut(), Relaxed);
    }
}
/// As many as run at the same time here, up to 16: a second one for each core still helps a little.
pub fn cores() -> usize {
    std::thread::available_parallelism().map_or(1, |n| n.get().min(16))
}
/// How many threads there are.
pub fn size() -> usize {
    SIZE.load(Relaxed).max(1)
}
thread_local!(static AMONG: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
/// Does this thread work on something that others may be working on, too: within `par`, `map` or `crowd`? Also if it is
/// the only one this time.
#[inline]
pub fn is_among() -> bool {
    AMONG.get() != 0
}
/// Does `f` as one of several threads would.
#[inline]
fn among<R>(f: impl FnOnce() -> R) -> R {
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            AMONG.set(AMONG.get() - 1);
        }
    }
    AMONG.set(AMONG.get() + 1);
    let _leave = Leave;
    f()
}
/// Runs `f(worker)` on `n` threads (inline when n == 1). Only one thread may use this, and not from within `f`.
pub fn par(n: usize, f: impl Fn(usize) + Sync) {
    let f = |i| among(|| f(i));
    let n = n.min(MAX);
    if n <= 1 {
        return f(0);
    }
    if IS_POOLED.get() {
        return shared(n, &f, null_mut());
    }
    start(n);
    let job = Job { run: &f, left: AtomicUsize::new(n - 1), main: current(), panic: Mutex::new(None) };
    let p = &job as *const Job as *mut Job<'static>;
    for s in &SEATS[1..n] {
        s.job.store(p, SeqCst);
    }
    for s in &SEATS[1..n] {
        if let Some(t) = unsafe { s.thread.load(SeqCst).as_ref() } {
            t.unpark();
        }
    }
    let mut r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(0)));
    // What nobody has begun yet is done here: that thread is late, or there is none.
    for (i, s) in SEATS.iter().enumerate().take(n).skip(1) {
        if !s.job.swap(null_mut(), SeqCst).is_null() {
            r = r.and(std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(i))));
            job.left.fetch_sub(1, AcqRel);
        }
    }
    let patience = Patience::new();
    while job.left.load(Acquire) != 0 {
        std::thread::park_timeout(Patience::NAP);
        patience.spent(|| format!("{} of {n} threads to do their part", job.left.load(Relaxed)));
    }
    if let Some(e) = job.panic.into_inner().unwrap().or(r.err()) {
        std::panic::resume_unwind(e);
    }
}
/// `f(state, i)` for all `i < n`, on several threads that each have a state; the results in order.
pub fn map<S, R: Send>(
    threads: usize,
    n: usize,
    new: impl Fn(usize) -> S + Sync,
    f: impl Fn(&mut S, usize) -> R + Sync,
) -> Vec<R> {
    if threads.min(n) <= 1 {
        return among(|| {
            let mut s = new(0);
            (0..n).map(|i| f(&mut s, i)).collect()
        });
    }
    struct Out<R>(*mut R);
    unsafe impl<R: Send> Sync for Out<R> {}
    let mut v: Vec<R> = Vec::with_capacity(n);
    let (out, next) = (&Out(v.as_mut_ptr()), AtomicUsize::new(0));
    par(threads.min(n), |w| {
        let mut s = new(w);
        loop {
            let i = next.fetch_add(1, Relaxed);
            if i >= n {
                break;
            }
            unsafe {
                out.0.add(i).write(f(&mut s, i));
            }
        }
    });
    unsafe {
        v.set_len(n);
    }
    v
}

// ---- In a project: one pool of threads for all crates, see project.rs.

/// Work that others may help with, while the one who has begun it waits for them.
struct Shared {
    run: *const (dyn Fn(usize) + Sync),
    /// The next number of a helper, and how many there may be.
    next: usize,
    most: usize,
    /// If there: who has left may be replaced by others while this says that there is work.
    wanted: *const AtomicBool,
    /// So many are at it.
    busy: usize,
    panic: Option<Box<dyn std::any::Any + Send>>,
}
/// A piece of work for one thread. What is more urgent has a larger number.
struct Task {
    urgent: (u8, usize),
    /// To have one order: what was asked for first goes first.
    nth: std::cmp::Reverse<usize>,
    run: Box<dyn FnOnce() + Send>,
}
impl PartialEq for Task {
    fn eq(&self, o: &Self) -> bool {
        (self.urgent, self.nth) == (o.urgent, o.nth)
    }
}
impl Eq for Task {}
impl PartialOrd for Task {
    fn partial_cmp(&self, o: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(o))
    }
}
impl Ord for Task {
    fn cmp(&self, o: &Self) -> std::cmp::Ordering {
        (self.urgent, self.nth).cmp(&(o.urgent, o.nth))
    }
}
#[derive(Default)]
struct Pool {
    tasks: std::collections::BinaryHeap<Task>,
    /// Addresses of `Shared`, each on the stack of the one who waits for it.
    open: Vec<usize>,
    asked: usize,
    /// Tasks that are waiting or being done.
    left: usize,
    /// Threads that have nothing to do.
    idle: usize,
}
static POOL: Mutex<Option<Pool>> = Mutex::new(None);
/// There may be something to do.
static WORK: Condvar = Condvar::new();
/// Somebody is done with a `Shared`, or all is done.
static DONE: Condvar = Condvar::new();
thread_local! {
    /// Is this a thread of the pool? Then what it splits is for the others there. Those of `SEATS` are for one thread
    /// at a time: a second one would take them away from the first, which then waits for ever. It is not for the whole
    /// process to say, as in one that stays the threads of the pool begin with the next build before `pool` is called.
    static IS_POOLED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
/// More urgent than helping others: what these wait for may depend on it.
pub const FIRST: u8 = 2;
/// Less urgent.
pub const LATER: u8 = 0;

/// Adds a task. `urgent`: `FIRST` or `LATER`, and which of these goes first.
pub fn task(urgent: (u8, usize), run: impl FnOnce() + Send + 'static) {
    let mut p = POOL.lock().unwrap();
    let p = p.get_or_insert_default();
    p.asked += 1;
    p.left += 1;
    p.tasks
        .push(Task { urgent, nth: std::cmp::Reverse(p.asked), run: Box::new(run) });
    WORK.notify_one();
}
/// Does all tasks, and those that they add, with `n` threads, of which the caller is one. The others stay and wait for
/// more: one that ended would still clean up when the process gives its memory back.
pub fn pool(n: usize) {
    static THERE: AtomicUsize = AtomicUsize::new(1);
    while THERE.load(Relaxed) < n.min(MAX) {
        let r = Builder::new().stack_size(256 << 20).spawn(|| {
            low(256 << 20);
            IS_POOLED.set(true);
            serve(true)
        });
        if let Err(e) = r {
            // The next build tries again.
            is_short_of_threads(e);
            break;
        }
        THERE.fetch_add(1, Relaxed);
    }
    IS_POOLED.set(true);
    serve(false);
    IS_POOLED.set(false);
}
/// Nothing that waits is begun any more.
pub fn stop() {
    if let Some(p) = &mut *POOL.lock().unwrap() {
        p.left -= p.tasks.len();
        p.tasks.clear();
        WORK.notify_all();
    }
}
/// What a thread notes for the work at hand is that of nobody else.
fn fresh() {
    crate::glob::show(false);
    crate::glob::GENERIC.set(false);
    crate::image::come_back();
}
/// `stays`: for good, else until all is done.
fn serve(stays: bool) {
    let mut lock = POOL.lock().unwrap();
    loop {
        let p = lock.get_or_insert_default();
        if !stays && p.left == 0 {
            return;
        }
        let first = p.tasks.peek().map(|t| t.urgent.0);
        // Those that somebody waits for, unless there is something that many wait for.
        let help = if first == Some(FIRST) {
            None
        } else {
            p.open.iter().copied().find(|s| {
                let s = unsafe { &*(*s as *const Shared) };
                if s.wanted.is_null() {
                    s.next < s.most
                } else {
                    s.busy + 1 < s.most && unsafe { (*s.wanted).swap(false, SeqCst) }
                }
            })
        };
        if let Some(at) = help {
            let (run, k) = {
                // It stays where it is as long as `busy` is not 0.
                let s = unsafe { &mut *(at as *mut Shared) };
                (s.next, s.busy) = (s.next + 1, s.busy + 1);
                (s.run, s.next - 1)
            };
            drop(lock);
            fresh();
            let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe { (*run)(k) }));
            lock = POOL.lock().unwrap();
            let s = unsafe { &mut *(at as *mut Shared) };
            s.busy -= 1;
            if let Err(e) = r {
                s.panic = Some(e);
            }
            if s.busy == 0 {
                DONE.notify_all();
            }
        } else if let Some(t) = p.tasks.pop() {
            drop(lock);
            fresh();
            (t.run)();
            lock = POOL.lock().unwrap();
            let p = lock.as_mut().unwrap();
            p.left -= 1;
            if p.left == 0 {
                WORK.notify_all();
            }
        } else {
            p.idle += 1;
            lock = WORK.wait(lock).unwrap();
            if let Some(p) = lock.as_mut() {
                p.idle -= 1;
            }
        }
    }
}
/// `f(k)` for the caller, `k` = 0, and for up to `n` - 1 others that have nothing else to do. These may leave when they
/// find nothing to do in it, and others come when `call` was used after that.
pub fn crowd(n: usize, f: impl Fn(usize) + Sync, wanted: &AtomicBool) {
    let f = |i| among(|| f(i));
    if n <= 1 {
        return f(0);
    }
    shared(n, &f, wanted)
}
/// There is work for one more in the `crowd` with this.
pub fn call(wanted: &AtomicBool) {
    if !wanted.swap(true, SeqCst) {
        let p = POOL.lock().unwrap();
        if p.as_ref().is_some_and(|p| p.idle != 0) {
            WORK.notify_one();
        }
    }
}
/// Waits a little for something that another thread is doing, longer each time.
pub fn wait(n: &mut u32) {
    *n += 1;
    match *n {
        0..30 => std::hint::spin_loop(),
        30..40 => std::thread::yield_now(),
        _ => std::thread::sleep(std::time::Duration::from_micros(20)),
    }
}
/// `par` in a project: whoever has nothing else to do helps. All numbers below `n` are used, if need be by the caller.
fn shared(n: usize, f: &(dyn Fn(usize) + Sync), wanted: *const AtomicBool) {
    // SAFETY: nobody uses it once this returns.
    let run = unsafe { std::mem::transmute::<*const (dyn Fn(usize) + Sync), *const (dyn Fn(usize) + Sync)>(f) };
    let mut s = Shared { run, next: 1, most: n, wanted, busy: 0, panic: None };
    let at = &raw mut s;
    {
        let mut p = POOL.lock().unwrap();
        let p = p.get_or_insert_default();
        p.open.push(at as usize);
        for _ in 0..p.idle.min(n - 1) {
            WORK.notify_one();
        }
    }
    let mut r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(0)));
    let mut lock = POOL.lock().unwrap();
    lock.as_mut().unwrap().open.retain(|x| *x != at as usize);
    let from = unsafe { std::mem::replace(&mut (*at).next, n) };
    if from < n && r.is_ok() && wanted.is_null() {
        drop(lock);
        r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| (from..n).for_each(f)));
        lock = POOL.lock().unwrap();
    }
    let patience = Patience::new();
    while unsafe { (*at).busy } != 0 {
        lock = DONE.wait_timeout(lock, Patience::NAP).unwrap().0;
        patience.spent(|| "those that help with something".into());
    }
    drop(lock);
    if let Some(e) = s.panic.take().or(r.err()) {
        std::panic::resume_unwind(e);
    }
}
