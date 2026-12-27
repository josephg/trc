//! Worker threads that live as long as the process. A compilation has about six parallel phases of a millisecond or
//! less, and starting eight threads takes a tenth of one; waking them a quarter of that.
use std::any::Any;
use std::ptr::null_mut;
use std::sync::atomic::{AtomicPtr, AtomicUsize, Ordering::*};
use std::sync::Mutex;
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
        eprintln!("error: cannot start a thread: {e}");
        std::process::exit(1);
    }
}
fn work(seat: &'static Seat, i: usize) -> ! {
    let mut me = current(); // for good: this never returns
                            // `SeqCst` here and in `par`: either that sees the handle and wakes us, or we see its job.
    seat.thread.store(&mut me, SeqCst);
    loop {
        let job = seat.job.load(SeqCst);
        if job.is_null() {
            park();
            continue;
        }
        seat.job.store(null_mut(), Relaxed);
        // The job is there until `left` says that all are done.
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
/// Runs `f(worker)` on `n` threads (inline when n == 1). Only one thread may use this, and not from within `f`.
pub fn par(n: usize, f: impl Fn(usize) + Sync) {
    let n = n.min(MAX);
    if n <= 1 {
        return f(0);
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
    let r = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| f(0)));
    while job.left.load(Acquire) != 0 {
        park();
    }
    if let Some(e) = job.panic.into_inner().unwrap().or(r.err()) {
        std::panic::resume_unwind(e);
    }
}
/// `f(worker)` on `n` threads, of which only the caller's has to come back. Then this is over, and there are no workers
/// any more.
#[cfg(target_os = "linux")]
pub fn last(n: usize, f: fn(usize)) {
    let job = Box::leak(Box::new(Job {
        run: Box::leak(Box::new(f)),
        left: AtomicUsize::new(n),
        main: current(),
        panic: Mutex::new(None),
    }));
    for s in &SEATS[1..n] {
        s.job.store(job, SeqCst);
    }
    for s in &SEATS[1..n] {
        if let Some(t) = unsafe { s.thread.load(SeqCst).as_ref() } {
            t.unpark();
        }
    }
    f(0)
}
/// `f(state, i)` for all `i < n`, on several threads that each have a state; the results in order.
pub fn map<S, R: Send>(
    threads: usize,
    n: usize,
    new: impl Fn(usize) -> S + Sync,
    f: impl Fn(&mut S, usize) -> R + Sync,
) -> Vec<R> {
    if threads.min(n) <= 1 {
        let mut s = new(0);
        return (0..n).map(|i| f(&mut s, i)).collect();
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
