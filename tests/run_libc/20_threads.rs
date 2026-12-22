// Threads that share memory through atomics: counters, a spin lock, a flag that publishes data, compare and exchange, sleeping order (Dekker) with fences.
use core::sync::atomic::{fence, AtomicBool, AtomicI16, AtomicPtr, AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::*};
extern "C" {
    fn pthread_create(t: *mut usize, attr: *const u8, f: extern "C" fn(*mut u8) -> *mut u8, arg: *mut u8) -> i32;
    fn pthread_join(t: usize, r: *mut *mut u8) -> i32;
    fn sched_yield() -> i32;
    fn exit(c: i32) -> !;
}
struct Lock { held: AtomicBool, v: AtomicPtr<[u64; 4]> }
static LOCK: Lock = Lock { held: AtomicBool::new(false), v: AtomicPtr::new(0 as *mut [u64; 4]) };
static ADD: AtomicU64 = AtomicU64::new(0); static BYTE: AtomicU8 = AtomicU8::new(0); static HALF: AtomicI16 = AtomicI16::new(0); static CAS: AtomicU32 = AtomicU32::new(0);
static BITS: AtomicU64 = AtomicU64::new(0); static NOT: AtomicU32 = AtomicU32::new(0); static MAX: AtomicUsize = AtomicUsize::new(0); static NTH: AtomicUsize = AtomicUsize::new(0);
static X: AtomicU32 = AtomicU32::new(0); static Y: AtomicU32 = AtomicU32::new(0); static ROUND: AtomicUsize = AtomicUsize::new(0); static DONE: AtomicU32 = AtomicU32::new(0); static SEEN: AtomicU32 = AtomicU32::new(0); static BAD: AtomicU32 = AtomicU32::new(0);
struct Msg { a: u64, b: u64 }
static BOX: AtomicPtr<Msg> = AtomicPtr::new(0 as *mut Msg);
const N: usize = 20000;

fn wait<F: Fn() -> bool>(f: F) { let mut n = 0; while !f() { n += 1; if n % 64 == 0 { unsafe { sched_yield(); } } core::hint::black_box(n); } }
extern "C" fn work(_: *mut u8) -> *mut u8 {
    let me = NTH.fetch_add(1, SeqCst);
    let mut i = 0;
    while i < N {
        ADD.fetch_add(3, Relaxed); BYTE.fetch_sub(1, Relaxed); HALF.fetch_add(-3, Relaxed);
        BITS.fetch_xor(1 << (me * 8 + i % 8), Relaxed); NOT.fetch_nand(!0, Relaxed); MAX.fetch_max(me * N + i, Relaxed);
        let mut c = CAS.load(Relaxed); while let Err(x) = CAS.compare_exchange_weak(c, c + 1, AcqRel, Relaxed) { c = x; }
        while LOCK.held.compare_exchange(false, true, Acquire, Relaxed).is_err() { wait(|| !LOCK.held.load(Relaxed)); }
        unsafe { let v = LOCK.v.load(Relaxed); (*v)[0] += 1; (*v)[1] += 2; (*v)[2] = (*v)[0] + (*v)[1]; }
        LOCK.held.store(false, Release);
        i += 1;
    }
    if me < 2 {
        // Of two that write and then read what the other wrote, one has to see it.
        for r in 0..2000usize {
            wait(|| ROUND.load(Acquire) == r);
            let (mine, other) = if me == 0 { (&X, &Y) } else { (&Y, &X) };
            let got = if r % 2 == 0 { mine.store(r as u32 + 1, SeqCst); other.load(SeqCst) } else { mine.store(r as u32 + 1, Relaxed); fence(SeqCst); other.load(Relaxed) };
            SEEN.fetch_add((got == r as u32 + 1) as u32, Relaxed);
            // The second one looks, and only then lets both go on.
            if DONE.fetch_add(1, AcqRel) % 2 == 1 { if SEEN.swap(0, Relaxed) == 0 { BAD.fetch_add(1, Relaxed); } ROUND.store(r + 1, Release); }
            wait(|| ROUND.load(Acquire) == r + 1);
        }
    }
    if me == 2 { for i in 1..500u64 { let mut m = Msg { a: i, b: !i }; BOX.store(&mut m, Release); wait(|| BOX.load(Acquire).is_null()); } }
    if me == 3 { for i in 1..500u64 { wait(|| !BOX.load(Relaxed).is_null()); let p = BOX.load(Acquire); unsafe { if (*p).a != i || (*p).b != !i { BAD.fetch_add(100, Relaxed); } } BOX.store(core::ptr::null_mut(), Release); } }
    0 as *mut u8
}
fn ck(b: bool, c: i32) { if !b { unsafe { exit(c) } } }
fn main() {
    let mut v = [0u64; 4]; LOCK.v.store(&mut v, Release);
    let mut t = [0usize; 4];
    for i in 0..4 { ck(unsafe { pthread_create(&mut t[i], 0 as *const u8, work, 0 as *mut u8) } == 0, 1); }
    for i in 0..4 { unsafe { pthread_join(t[i], 0 as *mut *mut u8); } }
    let n = N as u64 * 4;
    ck(ADD.load(SeqCst) == 3 * n, 2); ck(BYTE.load(SeqCst) == 0u8.wrapping_sub(n as u8), 3); ck(HALF.load(SeqCst) == (n as i64 * -3) as i16, 4); ck(CAS.load(SeqCst) == n as u32, 5);
    ck(BITS.load(SeqCst) == 0, 6); ck(NOT.load(SeqCst) == 0, 7); ck(MAX.load(SeqCst) == 4 * N - 1, 8);
    let v = unsafe { &*LOCK.v.load(Relaxed) }; ck(v[0] == n && v[1] == 2 * n && v[2] == 3 * n, 9);
    ck(BAD.load(SeqCst) == 0, 10);
}
