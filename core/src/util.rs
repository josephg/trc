//! Memory primitives. Everything large lives in reserved virtual memory: arrays never move, never
//! copy on growth, and only pay for the pages they touch.
use crate::{keys::Key, zeroed::Zeroed};
use std::cell::UnsafeCell;
use std::collections::HashMap;
use std::ffi::c_void;
use std::marker::PhantomData;
use std::ops::{Deref, Index, Range};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicU8, AtomicUsize, Ordering::*};
use std::sync::OnceLock;

extern "C" {
    fn mmap(a: *mut c_void, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut c_void;
}

/// Each table of the compiler asks for a reservation, about seventy in all: they are cut from one, so the system is
/// asked once. Without huge pages: most tables stay small, and where these are the default the first write to each
/// would clear one.
pub fn reserve(bytes: usize) -> *mut u8 {
    const ALL: usize = 32 << 30;
    static ROOM: Spin<(usize, usize)> = Spin(AtomicUsize::new(0), UnsafeCell::new((0, 0)));
    // What is smaller than this is there to be used.
    // In a project hundreds of crates ask, and each mapping makes all faults and the end of the process slower.
    let least = if crate::project::on() { 0 } else { 64 << 20 };
    if !(least..=ALL / 8).contains(&bytes) {
        let p = reserve_one(bytes);
        MAPS.add(p as usize, bytes);
        return p;
    }
    let mut l = ROOM.lock();
    let l = &mut *l;
    let n = bytes.next_multiple_of(PAGE);
    if l.1 - l.0 < n {
        let p = reserve_one(ALL) as usize;
        BLOCKS.add(p, ALL);
        *l = (p, p + ALL);
    }
    l.0 += n;
    MAPS.add((l.0 - n) | CUT, n);
    (l.0 - n) as *mut u8
}
/// PRIVATE|ANON|NORESERVE; FreeBSD reserves nothing and has NOCORE.
fn flags_of_reservation() -> i32 {
    if cfg!(target_os = "macos") {
        0x1002 | 0x40
    } else if cfg!(target_os = "freebsd") {
        0x1002 | 0x20000
    } else {
        0x22 | 0x4000
    }
}
fn reserve_one(bytes: usize) -> *mut u8 {
    let p = unsafe { mmap(std::ptr::null_mut(), bytes.max(1), 3, flags_of_reservation(), -1, 0) };
    assert!(p as isize != -1, "mmap of {bytes} bytes failed");
    // A crash should not write all of this to a core file. And where all get huge pages without asking, threads that
    // write to the same new one at once would each clear one, and throw away all but one.
    #[cfg(target_os = "linux")]
    if bytes >= 64 << 20 {
        unsafe {
            madvise(p, bytes, 16);
            madvise(p, bytes, 15);
        }
    } // MADV_DONTDUMP, MADV_NOHUGEPAGE
    p as *mut u8
}

/// No page is larger.
pub const PAGE: usize = 1 << 16;
/// Zeroing one huge page costs about as much as this many bytes' worth of faults on small ones.
const SMALL: usize = 256 << 10;
#[cfg(target_os = "linux")]
extern "C" {
    fn madvise(a: *mut c_void, l: usize, advice: i32) -> i32;
}
pub const HUGE: usize = 2 << 20;
/// So much source pays for huge pages.
pub const MUCH: usize = 2 << 20;
/// Huge pages, or none. Where Linux gives them to everybody, the first byte of each large table costs one: a small
/// program clears more memory than it uses.
pub fn huge_pages(on: bool) {
    #[cfg(target_os = "linux")]
    {
        extern "C" {
            fn prctl(o: i32, ...) -> i32;
        }
        unsafe {
            prctl(41, !on as u64, 0u64, 0u64, 0u64);
        }
    } // PR_SET_THP_DISABLE; may fail
    let _ = on;
}
/// This thread will soon write about these bytes of a reservation. On Linux one call gets all the pages, instead of a
/// fault for each.
#[inline]
pub fn soon_used(p: *mut u8, bytes: usize) {
    #[cfg(target_os = "linux")]
    {
        let s = p as usize & !4095;
        unsafe {
            madvise(s as *mut c_void, (p as usize + bytes).next_multiple_of(4096) - s, 23);
        }
    } // MADV_POPULATE_WRITE; may fail
    let _ = (p, bytes);
}
/// One thread will fill these `n` bytes, front to back. On Linux it gets the pages at once, huge ones where a whole one
/// fits.
pub fn will_fill(p: *mut u8, n: usize) {
    #[cfg(target_os = "linux")]
    if n >= HUGE {
        unsafe {
            let s = p.add(p.align_offset(HUGE));
            madvise(s as *mut c_void, (p as usize + n - s as usize) & !(HUGE - 1), 14);
        }
        return;
    } // MADV_HUGEPAGE
    soon_used(p, n);
}
/// Writes `b` to a new file. On Linux in pieces that it reads before: the kernel copies a page with one instruction,
/// which on x86-64 waits for line after line if they are not in the cache of this core. Here the processor asks for
/// many at once, which saves a third.
pub fn write_all(f: &mut std::fs::File, b: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    if cfg!(not(all(target_os = "linux", target_arch = "x86_64"))) {
        return f.write_all(b);
    }
    b.chunks(128 << 10).try_for_each(|b| {
        for l in b.chunks(64) {
            unsafe {
                (&raw const l[0]).read_volatile();
            }
        }
        f.write_all(b)
    })
}
/// Several threads will write all of these stretches of memory, each of them everywhere. On Linux they first get the
/// pages, each thread its own part: faults of several threads close to each other wait for one another, and on a huge
/// page each clears one and all but one are thrown away.
pub fn all_used(threads: usize, l: &[(*mut u8, usize)]) {
    if cfg!(target_os = "linux") && threads > 1 {
        let mut parts = vec![];
        for &(p, n) in l {
            let (mut s, e) = (p as usize, p as usize + n);
            #[cfg(target_os = "linux")]
            {
                let (a, b) = (s.next_multiple_of(HUGE), e & !(HUGE - 1));
                if a < b {
                    unsafe {
                        madvise(a as *mut c_void, b - a, 14);
                    }
                }
            } // MADV_HUGEPAGE
            while s < e {
                let t = e.min((s + 1).next_multiple_of(HUGE));
                parts.push((s, t));
                s = t;
            }
        }
        crate::par::map(threads, parts.len(), |_| (), |_, i| soon_used(parts[i].0 as *mut u8, parts[i].1 - parts[i].0));
    }
}
/// Like `reserve`, for memory filled front to back, of which about the first `sure` bytes will certainly be written.
/// Linux backs it with huge pages: one fault per 2 MB instead of 512. If it is not known whether enough gets used to
/// pay for one, the first `SMALL` bytes stay on small pages. (Advising more than gets used costs more than it saves.)
pub fn reserve_sure(bytes: usize, sure: usize) -> *mut u8 {
    reserve_more(0, bytes, sure, 0)
}
/// The same with `more` bytes behind it that will hardly ever be used, and `front` before it, a multiple of `PAGE`,
/// that something else fills. Returns the start of all.
pub fn reserve_more(front: usize, bytes: usize, sure: usize, more: usize) -> *mut u8 {
    #[cfg(target_os = "linux")]
    {
        let small = if sure >= 2 * SMALL { 0 } else { SMALL };
        if bytes >= HUGE + small {
            let n = if sure >= HUGE { sure } else { bytes - small } & !(HUGE - 1);
            unsafe {
                let p = reserve(front + bytes + more + HUGE).add(front + small);
                let p = p.add(p.align_offset(HUGE));
                madvise(p as *mut c_void, n, 14); // MADV_HUGEPAGE; only a hint, so failure is fine
                return p.sub(front + small);
            }
        }
    }
    let _ = sure;
    reserve(front + bytes + more)
}

/// Maps a file read-only at offset `at`, a multiple of `PAGE`, of `size` bytes, of which the rest reads as zeros and
/// can be written to from the next multiple of `PAGE` on. Pages are faulted in by whoever touches them first, which
/// moves the cost of reading into the parallel lexer. The file must not be truncated while the compiler runs. Returns
/// all of it and the length of the file.
pub fn map_file(path: &str, at: usize, size: usize) -> std::io::Result<(&'static [u8], usize)> {
    use std::os::fd::AsRawFd;
    let f = std::fs::File::open(path)?;
    let md = f.metadata()?;
    if !md.is_file() {
        return Err(std::io::Error::other("not a regular file"));
    }
    let len = md.len() as usize;
    if at + len + PAGE > size {
        return Err(std::io::Error::other("file too large"));
    }
    let p = reserve(size + HUGE);
    let p = unsafe { p.add(p.align_offset(HUGE)) };
    if len != 0 {
        // PROT_READ, MAP_PRIVATE | MAP_FIXED (over our own reservation)
        let q = unsafe { mmap(p.add(at) as *mut c_void, len, 1, 2 | 0x10, f.as_raw_fd(), 0) };
        if q as isize == -1 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok((unsafe { std::slice::from_raw_parts(p, size) }, len))
}

/// The same for text that is in memory.
pub fn copied(t: &[u8], at: usize, size: usize) -> (&'static [u8], usize) {
    let p = reserve(size + HUGE);
    unsafe {
        let p = p.add(p.align_offset(HUGE));
        std::ptr::copy_nonoverlapping(t.as_ptr(), p.add(at), t.len());
        (std::slice::from_raw_parts(p, size), t.len())
    }
}
/// `n` bytes of a file from `at` on, to read.
pub fn map_shared(f: &std::fs::File, at: u64, n: usize) -> std::io::Result<&'static [u8]> {
    use std::os::fd::AsRawFd;
    let p = unsafe { mmap(std::ptr::null_mut(), n, 1, 2, f.as_raw_fd(), at as i64) };
    if p as isize == -1 {
        return Err(std::io::Error::last_os_error());
    }
    // Of a file any part may have been read.
    for at in (0..n).step_by(64 << 20) {
        FILES.add(p as usize + at, (n - at).min(64 << 20));
    }
    Ok(unsafe { std::slice::from_raw_parts(p as *const u8, n) })
}
/// Asks for as many open files as the system lets a process have: at first that may be 256 on the Mac, 1024 on Linux.
#[cold]
pub fn allow_files() {
    extern "C" {
        fn getrlimit(what: i32, l: *mut [u64; 2]) -> i32;
        fn setrlimit(what: i32, l: *const [u64; 2]) -> i32;
    }
    let files = if cfg!(target_os = "linux") { 7 } else { 8 }; // `RLIMIT_NOFILE`
    let mut l = [0; 2];
    unsafe {
        if getrlimit(files, &mut l) == 0 {
            // The Mac refuses more than its `OPEN_MAX`.
            let most = if cfg!(target_os = "macos") { 10240 } else { u64::MAX };
            l[0] = l[0].max(l[1].min(most));
            setrlimit(files, &l);
        }
    }
}
/// Mapped memory, the start and length of each piece. What finds no room is not in it.
struct Pieces<const N: usize> {
    list: [(AtomicUsize, AtomicUsize); N],
    taken: AtomicUsize,
}
impl<const N: usize> Pieces<N> {
    const fn new() -> Self {
        let list = [const { (AtomicUsize::new(0), AtomicUsize::new(0)) }; N];
        Pieces { list, taken: AtomicUsize::new(0) }
    }
    fn add(&self, p: usize, n: usize) {
        if let Some(m) = self.list.get(self.taken.fetch_add(1, Relaxed)) {
            m.0.store(p, Relaxed);
            m.1.store(n, Release);
        }
    }
    fn len(&self) -> usize {
        self.taken.load(Acquire).min(N)
    }
}
/// Memory that is lent for a while in a process that stays: by size, the pieces that nobody has now. They are all 0.
static LENT: std::sync::Mutex<std::collections::BTreeMap<usize, Vec<usize>>> =
    std::sync::Mutex::new(std::collections::BTreeMap::new());
/// At least so many bytes, all 0, for as long as `hand_back` does not get them. Few sizes, so that pieces fit again.
pub fn lend(bytes: usize) -> *mut u8 {
    let n = bytes.max(1 << 20).next_power_of_two();
    let old = LENT.lock().unwrap().get_mut(&n).and_then(|l| l.pop());
    old.map_or_else(|| reserve(n), |p| p as *mut u8)
}
/// The same as `hand_back` for memory that is all 0 again: its pages stay, so that the next one has no faults.
pub fn hand_back_clean(p: *mut u8, bytes: usize) {
    let n = bytes.max(1 << 20).next_power_of_two();
    LENT.lock().unwrap().entry(n).or_default().push(p as usize);
}
/// Returns what `lend` has given for `bytes`. Nobody may use it any more.
pub fn hand_back(p: *mut u8, bytes: usize) {
    let n = bytes.max(1 << 20).next_power_of_two();
    // Else it stays as it is, and is not used again.
    if empty(p, n) {
        LENT.lock().unwrap().entry(n).or_default().push(p as usize);
    }
}
/// Gives back the memory of a reservation, but not its addresses. What is read there next is 0, if this worked.
fn empty(p: *mut u8, n: usize) -> bool {
    #[cfg(target_os = "linux")]
    return unsafe { madvise(p as *mut c_void, n, 4) == 0 }; // MADV_DONTNEED
                                                            // New pages in the same place.
    #[cfg(not(target_os = "linux"))]
    return unsafe { mmap(p as *mut c_void, n, 3, 0x1002 | 0x40 | 0x10, -1, 0) as usize == p as usize };
}
/// What was reserved, for `give_back` and `let_go`. All of it has room: Linux allows a process no more than 65530
/// mappings. The part that is not used costs nothing.
static MAPS: Pieces<65536> = Pieces::new();
/// Files, only for `let_go`: each image that is opened stays for good, and a large program makes hundreds.
static FILES: Pieces<1024> = Pieces::new();
/// Memory that does not belong to one compilation, see `give_back`.
pub fn reserve_kept(bytes: usize) -> *mut u8 {
    let p = reserve_one(bytes);
    MAPS.add(p as usize | KEPT, bytes);
    p
}
/// In the place where memory starts: it stays.
const KEPT: usize = 1;
/// The same: it is a part of one of `BLOCKS`.
const CUT: usize = 2;
/// The mappings that `reserve` cuts tables from.
static BLOCKS: Pieces<1024> = Pieces::new();
/// How many pieces of `MAPS` there are.
pub fn maps() -> usize {
    MAPS.len()
}
/// Gives back the memory of a compilation that is over, and whose tables nobody has a pointer to: all that was reserved
/// since `maps` returned `from`. No other thread may work now.
pub fn give_back(from: usize) {
    extern "C" {
        fn munmap(p: *mut c_void, n: usize) -> i32;
    }
    let mut to = from;
    for m in &MAPS.list[from..maps()] {
        let (p, n) = (m.0.load(Relaxed), m.1.load(Relaxed));
        if p & KEPT == 0 {
            let start = p & !CUT;
            LENT.lock()
                .unwrap()
                .values_mut()
                .for_each(|l| l.retain(|x| !(start..start + n).contains(x)));
            if p & CUT != 0 {
                // Its addresses stay ours: in a hole the system would put the stack of a new thread, and `let_go`,
                // which goes over the whole block, would clear that. Who still reads or writes there crashes.
                let flags = flags_of_reservation() | 0x10; // MAP_FIXED
                let p = unsafe { mmap(start as *mut c_void, n, 0, flags, -1, 0) };
                assert!(p as usize == start, "cannot give back {n} bytes");
            } else {
                unsafe {
                    munmap(start as *mut c_void, n);
                }
            }
            continue;
        }
        (MAPS.list[to].0.store(p, Relaxed), MAPS.list[to].1.store(n, Relaxed));
        to += 1;
    }
    MAPS.taken.store(to, Release);
}
/// How many threads that are no workers still need the heap, see `aside`.
static ASIDE: AtomicUsize = AtomicUsize::new(0);
/// Does something small on a thread of its own, which does not come back.
pub fn aside(f: impl FnOnce() + Send + 'static) {
    ASIDE.fetch_add(1, AcqRel);
    let r = std::thread::Builder::new().stack_size(64 << 10).spawn(move || {
        f();
        ASIDE.fetch_sub(1, AcqRel);
        rest()
    });
    if r.is_err() {
        ASIDE.fetch_sub(1, AcqRel);
    }
}
/// For a thread that nobody needs any more: it touches nothing until the process ends.
fn rest() -> ! {
    loop {
        std::thread::sleep(std::time::Duration::from_secs(1));
    }
}
/// Waits until `f` is true, but not for long: a thread that is stopped from outside, or is gone, must not keep a
/// process whose work is done. Was it?
#[cfg(target_os = "linux")]
fn soon(f: impl Fn() -> bool) -> bool {
    let start = std::time::Instant::now();
    while !f() {
        if start.elapsed().as_millis() >= 50 {
            return f();
        }
        std::thread::yield_now();
    }
    true
}
/// Ends the process. Linux gives the memory back on one thread, which takes 1 ms for 12 MB: if there is much, the
/// workers that there are do most of it before. `STUCK=1` is for tests/threads.py: one of them does not come then,
/// however much memory there is.
pub fn end(code: i32) -> ! {
    #[cfg(target_os = "linux")]
    {
        let much = || {
            std::fs::read_to_string("/proc/self/statm").is_ok_and(|t| {
                t.split(' ')
                    .nth(1)
                    .is_some_and(|n| n.parse().is_ok_and(|n: usize| n >= MUCH_LEFT >> 12))
            })
        };
        STUCK.store(std::env::var_os("STUCK").is_some(), Relaxed);
        if (2..=32).contains(&crate::par::size())
            && (STUCK.load(Relaxed) || much())
            && soon(|| ASIDE.load(Acquire) == 0)
        {
            extern "C" {
                fn atexit(f: extern "C" fn()) -> i32;
            }
            // Runs when Rust has flushed its output, and before what was registered earlier: the profile of an
            // instrumented build.
            unsafe {
                atexit(let_go);
            }
        }
    }
    std::process::exit(code)
}
#[cfg(target_os = "linux")]
const MUCH_LEFT: usize = 64 << 20;
#[cfg(target_os = "linux")]
static STUCK: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
/// The workers do not come back: what they would wait with is gone too. So nothing here may use the heap or the stack
/// of the caller.
#[cfg(target_os = "linux")]
extern "C" fn let_go() {
    const PIECE: usize = 8 << 20;
    /// Tables fill from the front: so many pieces of one, and then the rest, which is mostly empty, as the last.
    const FRONT: usize = 8;
    static HERE: AtomicUsize = AtomicUsize::new(0);
    /// 0 while some are still to come, then for good either `ALL_HERE` or `GIVEN_UP`: who comes later touches nothing,
    /// and the process ends the ordinary way.
    static STATE: AtomicUsize = AtomicUsize::new(0);
    const ALL_HERE: usize = 1;
    const GIVEN_UP: usize = 2;
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    static DONE: AtomicUsize = AtomicUsize::new(0);
    /// The blocks go in so many parts: which of their pages are there is not known, but that takes no time.
    const PARTS: usize = 256;
    fn blocks() -> usize {
        if crate::project::on() {
            BLOCKS.len() * PARTS
        } else {
            0
        }
    }
    fn all() -> usize {
        blocks() + (MAPS.len() + FILES.len()) * (FRONT + 1)
    }
    fn part(w: usize) {
        if w == 1 && STUCK.load(Relaxed) {
            rest();
        }
        // All of them: one that is not here may be starting, or ending its last piece of work, and needs the heap for
        // that.
        if HERE.fetch_add(1, AcqRel) + 1 == crate::par::size() {
            let _ = STATE.compare_exchange(0, ALL_HERE, AcqRel, Acquire);
        }
        if w != 0 {
            while STATE.load(Acquire) == 0 {
                std::thread::yield_now();
            }
        } else if !soon(|| STATE.load(Acquire) != 0) {
            let _ = STATE.compare_exchange(0, GIVEN_UP, AcqRel, Acquire);
        }
        if STATE.load(Acquire) == ALL_HERE {
            loop {
                let i = NEXT.fetch_add(1, Relaxed);
                if i >= all() {
                    break;
                }
                if i < blocks() {
                    let b = &BLOCKS.list[i / PARTS];
                    let n = b.1.load(Relaxed) / PARTS;
                    unsafe {
                        madvise((b.0.load(Relaxed) + i % PARTS * n) as *mut c_void, n, 4);
                    }
                    DONE.fetch_add(1, Release);
                    continue;
                }
                let i = i - blocks();
                let count = MAPS.len() + FILES.len();
                // Not all pieces of one after another, as they share what the kernel locks.
                let (i, k) = (i % count, i / count);
                let m = MAPS.list[..MAPS.len()].get(i).unwrap_or_else(|| &FILES.list[i - MAPS.len()]);
                let (p, n) = (m.0.load(Relaxed), m.1.load(Relaxed));
                if p & CUT != 0 && blocks() != 0 {
                    DONE.fetch_add(1, Release);
                    continue;
                }
                let p = p & !(KEPT | CUT);
                let (at, end) = ((k * PIECE).min(n), if k == FRONT { n } else { ((k + 1) * PIECE).min(n) });
                if at < end {
                    unsafe {
                        madvise((p + at) as *mut c_void, end - at, 4);
                    }
                } // MADV_DONTNEED
                DONE.fetch_add(1, Release);
            }
        }
        if w != 0 {
            rest();
        }
        // What is not done by then, the system does.
        if STATE.load(Acquire) == ALL_HERE {
            soon(|| DONE.load(Acquire) >= all());
        } else if STUCK.load(Relaxed) {
            eprintln!("a worker did not come");
        }
    }
    crate::par::last(crate::par::size(), part);
}
/// Says why the program ends if a page of a mapped file cannot be had. On tmpfs that happens also for a hole that is
/// only read, if no memory is left for it.
#[cfg(target_os = "linux")]
pub fn no_page() {
    extern "C" {
        fn signal(s: i32, f: extern "C" fn(i32)) -> usize;
        fn write(f: i32, p: *const u8, n: usize) -> isize;
        fn _exit(c: i32) -> !;
    }
    extern "C" fn tell(_: i32) {
        let t = "error: cannot read a page of a file: it has become shorter, or its disk, or the memory for temporary \
            files, is full\n";
        static SAID: AtomicUsize = AtomicUsize::new(0);
        while SAID.swap(1, Relaxed) != 0 {
            std::hint::spin_loop();
        }
        unsafe {
            write(2, t.as_ptr(), t.len());
            _exit(1)
        }
    }
    unsafe {
        signal(7, tell);
    } // SIGBUS
}
/// Makes room for many open files, as each crate that a program stands on is one. To be called before there is a second
/// thread: from then on the kernel waits for all processors when its table of 64 has to grow, 10 to 30 ms.
#[cfg(target_os = "linux")]
pub fn many_files() {
    extern "C" {
        fn fcntl(f: i32, what: i32, ...) -> i32;
        fn close(f: i32) -> i32;
    }
    const DUPFD: i32 = 0;
    let f = unsafe { fcntl(2, DUPFD, 500) };
    if f >= 0 {
        unsafe { close(f) };
    }
}
/// Gives back the place on the disk for these parts of a file (start, length), which were not written. Only macOS has
/// to be told; and whether it does it does not matter.
pub fn punch(_f: &std::fs::File, _l: &[(usize, usize)]) {
    #[cfg(target_os = "macos")]
    for &(at, n) in _l {
        use std::os::fd::AsRawFd;
        extern "C" {
            fn fcntl(f: i32, cmd: i32, ...) -> i32;
        }
        // F_PUNCHHOLE: two words of 32 bits that are zero, start, length.
        unsafe {
            fcntl(_f.as_raw_fd(), 99, &[0, at as i64, n as i64] as *const [i64; 3]);
        }
    }
}
/// Puts them at `p`, over a reservation. What is written there does not get into the file; without `writable` the
/// process ends where somebody tries.
pub fn map_over(p: *mut u8, f: &std::fs::File, at: u64, n: usize, writable: bool) -> std::io::Result<()> {
    use std::os::fd::AsRawFd;
    let p = unsafe { mmap(p as *mut c_void, n, if writable { 3 } else { 1 }, 2 | 0x10, f.as_raw_fd(), at as i64) };
    if p as isize == -1 {
        Err(std::io::Error::last_os_error())
    } else {
        Ok(())
    }
}

/// How much of a table comes from images, and which pages of that somebody may have written since: all that writes to a
/// table asks for the row here, so nobody has to compare all of it with the file to know what has changed.
pub struct Old {
    /// The size of a row, and how many rows there are from images. Offsets are from the front of the table.
    size: usize,
    rows: AtomicUsize,
    pages: OnceLock<Vec<AtomicU64>>,
}
impl Old {
    const PAGE: usize = 4096;
    fn new(size: usize) -> &'static Self {
        Box::leak(Box::new(Old { size, rows: 0.into(), pages: OnceLock::new() }))
    }
    /// The first `n` bytes come from images. Before anybody writes there.
    pub fn from_images(&self, n: usize) {
        let pages = (0..n.div_ceil(Self::PAGE).div_ceil(64)).map(|_| AtomicU64::new(0)).collect();
        assert!(self.pages.set(pages).is_ok(), "a table gets its rows from images once");
        self.rows.store(n.saturating_sub(FRONT).div_ceil(self.size.max(1)), Release);
    }
    /// Something may write to row `i`.
    #[inline(always)]
    fn writes(&self, i: usize) {
        if i < self.rows.load(Relaxed) {
            self.note(FRONT + i * self.size..FRONT + (i + 1) * self.size);
        }
    }
    /// Something writes there.
    #[inline(never)]
    pub fn note(&self, bytes: Range<usize>) {
        let pages = self.pages.get().expect("rows from images have pages");
        for k in bytes.start / Self::PAGE..bytes.end.div_ceil(Self::PAGE) {
            // The last row may end behind what is from images.
            if let Some(word) = pages.get(k / 64).filter(|w| w.load(Relaxed) >> (k % 64) & 1 == 0) {
                word.fetch_or(1 << (k % 64), Relaxed);
            }
        }
    }
    /// The parts of `bytes` that may differ from the images, counted from its start. The front always may: the length
    /// is there.
    pub fn may_differ(&self, bytes: Range<usize>) -> Vec<Range<usize>> {
        let Some(pages) = self.pages.get() else {
            return vec![0..bytes.len()];
        };
        let written = |k: usize| k == 0 || pages.get(k / 64).is_none_or(|w| w.load(Relaxed) >> (k % 64) & 1 != 0);
        let mut l: Vec<Range<usize>> = vec![];
        for k in (bytes.start / Self::PAGE..bytes.end.div_ceil(Self::PAGE)).filter(|k| written(*k)) {
            let x = (k * Self::PAGE).max(bytes.start) - bytes.start;
            let y = ((k + 1) * Self::PAGE).min(bytes.end) - bytes.start;
            match l.last_mut() {
                Some(last) if last.end == x => last.end = y,
                _ => l.push(x..y),
            }
        }
        l
    }
}

/// Append-only array with a stable address. `push` needs external synchronisation; reads of published elements are
/// free. The length sits in front of the elements: it changes while other threads read the pointers here, which must
/// not share its cache line.
pub struct VArr<T, K = usize> {
    ptr: *mut T,
    cap: usize,
    /// How many there are: before the first one, or where the crate that has this part counts, see shared.rs.
    n: *const AtomicUsize,
    /// See `shared::TABLES`.
    pub table: u8,
    pub old: &'static Old,
    key: PhantomData<fn(K)>,
}
/// Keeps a value that several threads write away from its neighbours.
#[repr(align(128))]
#[derive(Default)]
pub struct Alone<T>(pub T);
pub const FRONT: usize = 128;
/// A lock for sections of a few dozen instructions: waiting for one must not put the thread to sleep.
#[derive(Default)]
pub struct Spin<T>(AtomicUsize, UnsafeCell<T>);
unsafe impl<T: Send> Sync for Spin<T> {}
pub struct Held<'a, T>(&'a Spin<T>);
impl<T> Spin<T> {
    #[inline]
    pub fn lock(&self) -> Held<'_, T> {
        let mut n = 0u32;
        while self.0.compare_exchange_weak(0, 1, Acquire, Relaxed).is_err() {
            while self.0.load(Relaxed) != 0 {
                n += 1;
                if n % 256 == 0 {
                    std::thread::yield_now();
                } else {
                    std::hint::spin_loop();
                }
            }
        }
        Held(self)
    }
}
impl<T> Drop for Held<'_, T> {
    #[inline]
    fn drop(&mut self) {
        self.0 .0.store(0, Release);
    }
}
impl<T> Deref for Held<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        unsafe { &*self.0 .1.get() }
    }
}
impl<T> std::ops::DerefMut for Held<'_, T> {
    fn deref_mut(&mut self) -> &mut T {
        unsafe { &mut *self.0 .1.get() }
    }
}
unsafe impl<T, K> Sync for VArr<T, K> {}
unsafe impl<T, K> Send for VArr<T, K> {}
/// Macros can make any amount of code of a few lines.
#[cold]
#[inline(never)]
fn full() -> ! {
    crate::glob::fail(0, "the program is too big: a table of the compiler is full")
}
#[cold]
#[inline(never)]
#[track_caller]
fn behind(i: usize, cap: usize) -> ! {
    panic!("row {i} is behind a table with room for {cap}")
}
impl<T: Copy + Zeroed, K> VArr<T, K> {
    fn at_front(p: *mut u8, cap: usize) -> Self {
        const { assert!(std::mem::align_of::<T>() <= FRONT) };
        VArr {
            ptr: unsafe { p.add(FRONT) } as *mut T,
            cap,
            n: p as *const AtomicUsize,
            table: 0,
            old: Old::new(std::mem::size_of::<T>()),
            key: PhantomData,
        }
    }
    /// For arrays that are filled front to back and may get large.
    pub fn large(cap: usize) -> Self {
        Self::at_front(unsafe { reserve_sure(cap * std::mem::size_of::<T>() + FRONT, 0) }, cap)
    }
    pub fn new(cap: usize) -> Self {
        Self::at_front(reserve(cap * std::mem::size_of::<T>() + FRONT), cap)
    }
}
impl<T: Copy, K: Key> VArr<T, K> {
    #[inline]
    pub fn len(&self) -> usize {
        self.count().load(Acquire)
    }
    #[inline]
    pub fn push(&self, v: T) -> K::New {
        let n = self.count().load(Relaxed);
        if n >= self.cap {
            full();
        }
        unsafe { self.ptr.add(n).write(v) };
        if cfg!(debug_assertions) {
            assert_eq!(self.count().swap(n + 1, AcqRel), n, "two threads push to one table");
        } else {
            self.count().store(n + 1, Release);
        }
        K::new(n)
    }
    /// Appends a run of elements. Safe to call from several threads as long as nobody uses `push`.
    pub fn extend(&self, v: &[T]) -> K::New {
        let n = self.count().fetch_add(v.len(), AcqRel);
        if n + v.len() > self.cap {
            full();
        }
        unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), self.ptr.add(n), v.len()) };
        K::new(n)
    }
    /// Claims `n` consecutive elements, to be written by the caller. Thread-safe like `extend`.
    pub fn alloc(&self, n: usize) -> *mut T {
        let i = self.count().fetch_add(n, AcqRel);
        if i + n > self.cap {
            full();
        }
        unsafe { self.ptr.add(i) }
    }
    #[inline]
    pub fn set(&self, i: K, v: T) {
        let i = i.row();
        debug_assert!(i < self.cap);
        self.old.writes(i);
        unsafe { self.ptr.add(i).write(v) }
    }
    #[inline]
    #[allow(clippy::mut_from_ref)]
    #[track_caller]
    pub fn at(&self, i: K) -> &mut T {
        let i = i.row();
        self.has(i);
        self.old.writes(i);
        unsafe { &mut *self.ptr.add(i) }
    }
    #[inline]
    #[track_caller]
    pub fn slice(&self, s: K, n: usize) -> &[T] {
        let s = s.row();
        debug_assert!(s + n <= self.len());
        if s > self.cap || n > self.cap - s {
            behind(s.saturating_add(n), self.cap);
        }
        unsafe { std::slice::from_raw_parts(self.ptr.add(s), n) }
    }
    pub fn set_len(&self, n: usize) {
        self.count().store(n, Release);
        if n > self.cap {
            full();
        }
    }
    /// `set` for values that other threads look for without a lock: they see (with `read`) the whole value, and all
    /// that was written before it.
    #[inline]
    pub fn publish(&self, i: K, v: T) {
        let i = i.row();
        debug_assert!(i < self.cap);
        const { assert!(std::mem::align_of::<T>() == std::mem::size_of::<T>()) };
        self.old.writes(i);
        unsafe {
            match std::mem::size_of::<T>() {
                1 => (*(self.ptr.add(i) as *const AtomicU8)).store(std::mem::transmute_copy(&v), Release),
                4 => (*(self.ptr.add(i) as *const AtomicU32)).store(std::mem::transmute_copy(&v), Release),
                8 => (*(self.ptr.add(i) as *const AtomicU64)).store(std::mem::transmute_copy(&v), Release),
                _ => unreachable!(),
            }
        }
    }
    /// `set` for a table that is filled in any order, a row for each of another one. It is as long as its last row.
    #[inline]
    pub fn put(&self, i: K, v: T) {
        self.set(i, v);
        self.count().fetch_max(i.row() + 1, AcqRel);
    }
    /// Where entry `i` is, for what is read and written in some other way.
    #[inline]
    pub fn spot(&self, i: K) -> *mut T {
        let i = i.row();
        debug_assert!(i < self.cap, "{i} is behind a table for {}", self.cap);
        self.old.writes(i);
        unsafe { self.ptr.add(i) }
    }
    pub fn raw(&self) -> *mut T {
        self.ptr
    }
}
impl<T: Copy, K: Key> VArr<T, K> {
    #[inline]
    pub fn raw_get(&self, i: K::New) -> T {
        let i = K::row_of(i);
        debug_assert!(i < self.cap);
        unsafe { *self.ptr.add(i) }
    }
    #[inline]
    pub fn read(&self, i: K::New) -> T {
        let i = K::row_of(i);
        debug_assert!(i < self.cap);
        let p = unsafe { self.ptr.add(i) };
        unsafe {
            match std::mem::size_of::<T>() {
                1 => std::mem::transmute_copy(&(*(p as *const AtomicU8)).load(Acquire)),
                4 => std::mem::transmute_copy(&(*(p as *const AtomicU32)).load(Acquire)),
                8 => std::mem::transmute_copy(&(*(p as *const AtomicU64)).load(Acquire)),
                _ => unreachable!(),
            }
        }
    }
}
impl<T, K> VArr<T, K> {
    pub fn cap(&self) -> usize {
        self.cap
    }
    /// The same rows for somebody else, who counts with `n` and may go up to `cap`.
    /// # Safety
    /// No two may write the same rows.
    pub unsafe fn part(&self, n: &'static AtomicUsize, cap: usize, table: u8) -> Self {
        VArr { ptr: self.ptr, cap, n, table, old: self.old, key: PhantomData }
    }
    /// The same table, with all that is and will be in it.
    pub fn shared(&self) -> Self {
        VArr { ..*self }
    }
    /// Stops the compiler if there is no room for a row `i`: a number of something else, or with a flag still in it,
    /// must not give what lies behind the table. It is the room and not the length that counts, as that lies beside the
    /// pointer, where the length would be one more line of the cache: docs/research/table-checks.md has what each
    /// costs. A row between the two is all 0, which is a value of `T`, as it is `Zeroed`. With debug assertions the
    /// length counts.
    #[inline(always)]
    #[track_caller]
    fn has(&self, i: usize) {
        debug_assert!(i < self.count().load(Relaxed));
        if i >= self.cap {
            behind(i, self.cap);
        }
    }
    #[inline]
    fn count(&self) -> &AtomicUsize {
        unsafe { &*self.n }
    }
}
impl<T, K: Key> Index<K> for VArr<T, K> {
    type Output = T;
    #[inline]
    #[track_caller]
    fn index(&self, i: K) -> &T {
        let i = i.row();
        self.has(i);
        unsafe { &*self.ptr.add(i) }
    }
}
/// A table whose reads are not checked, but with debug assertions. By choice, and only for two: `G::tys` and
/// `G::tylist` make half of all reads of tables, and to check them, too, costs about as much as all others together.
/// Not yet is it the type of the index that makes sure: a `Ty` with a pointer, a local one or `Ty::NONE` reads far
/// outside of the table.
#[repr(transparent)]
pub struct Hot<T, K = usize>(pub VArr<T, K>);
impl<T, K> Deref for Hot<T, K> {
    type Target = VArr<T, K>;
    #[inline(always)]
    fn deref(&self) -> &VArr<T, K> {
        &self.0
    }
}
impl<T: Copy, K: Key> Hot<T, K> {
    pub fn shared(&self) -> Self {
        Hot(self.0.shared())
    }
    #[inline]
    #[cfg_attr(debug_assertions, track_caller)]
    pub fn slice(&self, s: K, n: usize) -> &[T] {
        let s = s.row();
        debug_assert!(s + n <= self.len());
        // SAFETY: none in a build without debug assertions, see above: whoever asks must have it from a type.
        unsafe { std::slice::from_raw_parts(self.0.ptr.add(s), n) }
    }
}
impl<T, K: Key> Index<K> for Hot<T, K> {
    type Output = T;
    #[inline]
    #[cfg_attr(debug_assertions, track_caller)]
    fn index(&self, i: K) -> &T {
        let i = i.row();
        debug_assert!(i < self.0.count().load(Relaxed));
        // SAFETY: as for `slice`.
        unsafe { &*self.0.ptr.add(i) }
    }
}

/// Finds entries of a list by a key, the last one first, where the list grows and shrinks only at its end: each entry
/// knows the one before it in the same bucket. The list itself is the caller's.
#[derive(Default)]
pub struct Buckets {
    /// Of each bucket the last entry + 1.
    last: Vec<u32>,
    /// Of each entry its key, mixed, and the entry + 1 before it in its bucket.
    before: Vec<(u32, u32)>,
}
impl Buckets {
    #[inline]
    fn mixed(key: (u32, u32)) -> u32 {
        key.0.wrapping_mul(0x9e37_79b1) ^ key.1.wrapping_mul(0x85eb_ca6b)
    }
    /// The number of buckets is a power of two, at least 256.
    #[inline]
    fn bucket(&self, mixed: u32) -> usize {
        (mixed >> (32 - self.last.len().trailing_zeros())) as usize
    }
    /// The next entry of the list has this key.
    pub fn push(&mut self, key: (u32, u32)) {
        if self.before.len() >= 4 * self.last.len() {
            self.grow();
        }
        let mixed = Self::mixed(key);
        let of = self.bucket(mixed);
        self.before.push((mixed, self.last[of]));
        self.last[of] = self.before.len() as u32;
    }
    #[cold]
    fn grow(&mut self) {
        let n = (8 * self.last.len()).max(256);
        self.last.clear();
        self.last.resize(n, 0);
        for i in 0..self.before.len() {
            let of = self.bucket(self.before[i].0);
            self.before[i].1 = std::mem::replace(&mut self.last[of], i as u32 + 1);
        }
    }
    pub fn truncate(&mut self, n: usize) {
        while self.before.len() > n {
            let (mixed, before) = self.before.pop().unwrap();
            let of = self.bucket(mixed);
            self.last[of] = before;
        }
    }
    /// The last entry that may have this key and for which `is_it` holds.
    #[inline]
    pub fn find(&self, key: (u32, u32), is_it: impl Fn(usize) -> bool) -> Option<usize> {
        if self.last.is_empty() {
            return None;
        }
        let mut next = self.last[self.bucket(Self::mixed(key))];
        while next != 0 {
            let i = next as usize - 1;
            if is_it(i) {
                return Some(i);
            }
            next = self.before[i].1;
        }
        None
    }
}

/// For `N` lists of notes about instructions, from which those about instruction `n` and later are taken out time and
/// again: how much of each list need not be looked at, as it was before that only about earlier ones.
pub struct Settled<const N: usize> {
    /// The first so many notes of each list are about instructions below the first number.
    marks: Vec<(u32, [u32; N])>,
}
impl<const N: usize> Default for Settled<N> {
    fn default() -> Self {
        Settled { marks: vec![] }
    }
}
impl<const N: usize> Settled<N> {
    /// From where on to look for notes about instruction `n` and later.
    pub fn before(&mut self, n: u32) -> [u32; N] {
        while self.marks.last().is_some_and(|m| m.0 > n) {
            self.marks.pop();
        }
        self.marks.last().map_or([0; N], |m| m.1)
    }
    /// All notes in the lists, which are so long, are about instructions below `n`: the last that `before` was asked
    /// for.
    pub fn set(&mut self, n: u32, lens: [usize; N]) {
        let lens = lens.map(|x| x as u32);
        match self.marks.last_mut() {
            Some(m) if m.0 == n => m.1 = lens,
            _ => self.marks.push((n, lens)),
        }
    }
    /// List `k` has a new note at `i`, not at its end.
    pub fn inserted(&mut self, k: usize, i: usize) {
        for m in &mut self.marks {
            m.1[k] = m.1[k].min(i as u32);
        }
    }
    pub fn clear(&mut self) {
        self.marks.clear();
    }
}
/// Keeps of the entries from number `from` on those that `keep` holds for.
pub fn retain_from<T: Copy>(l: &mut Vec<T>, from: u32, mut keep: impl FnMut(&T) -> bool) {
    let mut to = from as usize;
    // Only so often, or it would be as slow as looking at all of them.
    debug_assert!(l.len() > 1000 || l[..to].iter().all(&mut keep));
    for i in to..l.len() {
        if keep(&l[i]) {
            l[to] = l[i];
            to += 1;
        }
    }
    l.truncate(to);
}

/// Phase-disciplined shared cell: written only in serial phases.
#[derive(Default)]
pub struct Phase<T>(UnsafeCell<T>);
unsafe impl<T> Sync for Phase<T> {}
impl<T> Phase<T> {
    pub const fn new(v: T) -> Self {
        Phase(UnsafeCell::new(v))
    }
    #[allow(clippy::mut_from_ref)]
    pub fn get_mut(&self) -> &mut T {
        unsafe { &mut *self.0.get() }
    }
}
impl<T> Deref for Phase<T> {
    type Target = T;
    #[inline]
    fn deref(&self) -> &T {
        unsafe { &*self.0.get() }
    }
}

/// Equality of short lists, without a call of `memcmp`.
#[inline]
pub fn same<T: PartialEq>(a: &[T], b: &[T]) -> bool {
    a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x == y)
}
/// A list, mostly of types, that is rarely long: up to 8 without an allocation.
pub struct Few<T> {
    n: usize,
    /// The first `n` are set, if there are not more than fit.
    a: [std::mem::MaybeUninit<T>; 8],
    v: Vec<T>,
}
impl<T: Copy> Few<T> {
    /// An empty list, to be filled where it is: types are made of others all the time, and to clear and move this for
    /// each took 2 % of a compilation.
    #[inline(always)]
    pub const fn new() -> Self {
        Few { n: 0, a: [std::mem::MaybeUninit::uninit(); 8], v: vec![] }
    }
    /// Adds `f(i)` for each `i` in `s..s + n`.
    #[inline]
    pub fn fill(&mut self, s: u32, n: u32, mut f: impl FnMut(u32) -> T) -> &[T] {
        for i in s..s + n {
            self.push(f(i));
        }
        self
    }
    #[inline]
    pub fn push(&mut self, x: T) {
        if self.n < 8 {
            self.a[self.n].write(x);
        } else {
            if self.n == 8 {
                self.v.extend(self.a.map(|x| unsafe { x.assume_init() }));
            }
            self.v.push(x);
        }
        self.n += 1;
    }
}
impl<T> Deref for Few<T> {
    type Target = [T];
    #[inline]
    fn deref(&self) -> &[T] {
        if self.n <= 8 {
            unsafe { std::slice::from_raw_parts(self.a.as_ptr() as *const T, self.n) }
        } else {
            &self.v
        }
    }
}

#[inline]
pub fn mix(a: u64, b: u64) -> u64 {
    let r = (a as u128) * (b as u128);
    (r as u64) ^ ((r >> 64) as u64)
}

/// A value for each number, of which few are asked about: numbers of items and types have wide gaps, and a list as long
/// as the largest would have to be cleared for each reader of bodies. What was never set is the default.
#[derive(Default)]
pub struct Pages<T> {
    /// Which of `pages` has the numbers that begin with this.
    at: HashMap<u32, u32, crate::ids::Bh>,
    pages: Vec<[T; PAGE_OF]>,
    /// The last one that was asked for.
    last: std::cell::Cell<(u32, u32)>,
}
const PAGE_OF: usize = 128;
impl<T: Copy + Default> Pages<T> {
    #[inline]
    fn page(&self, k: u32) -> Option<u32> {
        let l = self.last.get();
        if l.0 == k + 1 {
            return Some(l.1);
        }
        let p = *self.at.get(&k)?;
        self.last.set((k + 1, p));
        Some(p)
    }
    #[inline]
    pub fn get(&self, i: usize) -> T {
        match self.page((i / PAGE_OF) as u32) {
            Some(p) => self.pages[p as usize][i % PAGE_OF],
            None => T::default(),
        }
    }
    #[inline]
    pub fn at(&mut self, i: usize) -> &mut T {
        let k = (i / PAGE_OF) as u32;
        let p = self.page(k).unwrap_or_else(|| {
            let p = self.pages.len() as u32;
            self.pages.push([T::default(); PAGE_OF]);
            self.at.insert(k, p);
            p
        });
        &mut self.pages[p as usize][i % PAGE_OF]
    }
}

/// Starts `c`, a program that this process may just have written. Another thread that starts one at the same moment has
/// a copy of the file still open for writing in the new process, until that becomes its program: then the system says
/// that the file is busy.
pub fn start(c: &mut std::process::Command) -> std::io::Result<std::process::Child> {
    const BUSY: i32 = 26;
    let mut n = 0;
    loop {
        match c.spawn() {
            Err(e) if e.raw_os_error() == Some(BUSY) && n < 200 => {
                n += 1;
                std::thread::sleep(std::time::Duration::from_micros(500));
            }
            r => return r,
        }
    }
}
