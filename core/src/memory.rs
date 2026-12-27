//! The memory of the process: everything large lies in reserved virtual memory, which takes room only where it is
//! written, and files are mapped. Only this asks the system for memory; what lies there is for others.
use crate::{util::Spin, zeroed::Zeroed};
use std::ffi::c_void;
use std::marker::PhantomData;
use std::ops::Deref;
use std::sync::atomic::{AtomicU32, AtomicUsize, Ordering::*};

extern "C" {
    fn mmap(a: *mut c_void, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut c_void;
}

/// A stretch of memory, or none. Threads may write it at the same time, each a place that it took for itself, and read
/// what is written: whoever hands out places sees to that. That nobody goes beyond the end is looked at here.
#[derive(Clone, Copy)]
pub struct Stretch {
    p: *mut u8,
    n: usize,
}
// SAFETY: see above.
unsafe impl Send for Stretch {}
unsafe impl Sync for Stretch {}
impl Default for Stretch {
    fn default() -> Self {
        Stretch::NOTHING
    }
}
impl Stretch {
    pub const NOTHING: Stretch = Stretch { p: std::ptr::null_mut(), n: 0 };
    /// What is there already, only to be read: behind a reference nothing may change, and the compiler counts on it.
    pub fn over(b: &'static [u8]) -> Stretch {
        Stretch { p: b.as_ptr().cast_mut(), n: b.len() }
    }
    /// Memory of others that may be written, as each of its words may.
    pub fn of_atoms(l: &'static [AtomicU32]) -> Stretch {
        Stretch { p: l.as_ptr() as *mut u8, n: std::mem::size_of_val(l) }
    }
    #[inline(always)]
    pub fn len(self) -> usize {
        self.n
    }
    #[inline(always)]
    pub fn start(self) -> *mut u8 {
        self.p
    }
    #[inline(always)]
    #[track_caller]
    fn at(self, at: usize, n: usize) -> *mut u8 {
        assert!(at <= self.n && n <= self.n - at, "a place behind the end of a stretch of memory");
        self.p.wrapping_add(at)
    }
    /// A part of it, as a stretch of its own.
    #[track_caller]
    pub fn cut(self, at: usize, n: usize) -> Stretch {
        Stretch { p: self.at(at, n), n }
    }
    #[inline(always)]
    #[track_caller]
    pub fn put(self, at: usize, b: &[u8]) {
        // SAFETY: there is room, and only this thread is there.
        unsafe { std::ptr::copy_nonoverlapping(b.as_ptr(), self.at(at, b.len()), b.len()) };
    }
    pub fn clear(self, at: usize, n: usize) {
        // SAFETY: as in `put`.
        unsafe { std::ptr::write_bytes(self.at(at, n), 0, n) };
    }
    /// Moves `n` bytes within it.
    pub fn shift(self, from: usize, to: usize, n: usize) {
        // SAFETY: both places are there.
        unsafe { std::ptr::copy(self.at(from, n), self.at(to, n), n) };
    }
    /// What has been written there.
    #[inline(always)]
    #[track_caller]
    pub fn part(&self, at: usize, n: usize) -> &[u8] {
        if n == 0 {
            return &[];
        }
        // SAFETY: there is so much, all of it 0 or written, and nobody writes it while this thread looks at it.
        unsafe { std::slice::from_raw_parts(self.at(at, n), n) }
    }
    #[inline]
    pub fn byte(self, at: usize) -> u8 {
        self.part(at, 1)[0]
    }
    #[inline]
    pub fn word(self, at: usize) -> u32 {
        u32::from_le_bytes(*self.part(at, 4).first_chunk().unwrap())
    }
    #[inline]
    pub fn put_word(self, at: usize, x: u32) {
        self.put(at, &x.to_le_bytes());
    }
    /// All of it, for the one who has it alone and keeps it.
    pub fn own(self) -> &'static mut [u8] {
        if self.n == 0 {
            return &mut [];
        }
        // SAFETY: the caller got it from one of the fns below and has told nobody else.
        unsafe { std::slice::from_raw_parts_mut(self.p, self.n) }
    }
    /// Puts `n` bytes of a file at a place, from `off` on. What is written there does not get into the file.
    pub fn map(self, at: usize, f: &std::fs::File, off: u64, n: usize) -> std::io::Result<()> {
        use std::os::fd::AsRawFd;
        let to = self.at(at, n);
        // SAFETY: over a part of it, as when it is written.
        let p = unsafe { mmap(to as *mut c_void, n, 3, 2 | 0x10, f.as_raw_fd(), off as i64) };
        if p as isize == -1 {
            return Err(std::io::Error::last_os_error());
        }
        Ok(())
    }
    /// This thread will soon write about these bytes of a reservation. On Linux one call gets all the pages, instead
    /// of a fault for each.
    #[inline]
    pub fn soon_used(self, at: usize, n: usize) {
        written_soon(self.p as usize + at, n);
    }
}
/// The same for a list.
pub fn soon_written(l: &[u8]) {
    written_soon(l.as_ptr() as usize, l.len());
}
#[inline]
fn written_soon(p: usize, n: usize) {
    if cfg!(target_os = "linux") {
        hint(p & !4095, (p + n).next_multiple_of(4096) - (p & !4095), Hint::Written);
    }
}
/// Each table of the compiler asks for a reservation, about seventy in all: they are cut from one, so the system is
/// asked once. Without huge pages: most tables stay small, and where these are the default the first write to each
/// would clear one.
pub fn reserve(bytes: usize) -> Stretch {
    const ALL: usize = 32 << 30;
    static LOCK: Spin = Spin::new();
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    static END: AtomicUsize = AtomicUsize::new(0);
    // What is smaller than this is there to be used.
    // In a project hundreds of crates ask, and each mapping makes all faults and the end of the process slower.
    let least = if crate::project::on() { 0 } else { 64 << 20 };
    if !(least..=ALL / 8).contains(&bytes) {
        let p = reserve_one(bytes);
        MAPS.add(p.p as usize, bytes);
        return p;
    }
    let _held = LOCK.lock();
    let n = bytes.next_multiple_of(PAGE);
    if END.load(Relaxed) - NEXT.load(Relaxed) < n {
        let p = reserve_one(ALL).p as usize;
        BLOCKS.add(p, ALL);
        NEXT.store(p, Relaxed);
        END.store(p + ALL, Relaxed);
    }
    let p = NEXT.fetch_add(n, Relaxed);
    MAPS.add(p | CUT, n);
    Stretch { p: p as *mut u8, n: bytes }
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
fn reserve_one(bytes: usize) -> Stretch {
    // SAFETY: new memory, wherever the system likes.
    let p = unsafe { mmap(std::ptr::null_mut(), bytes.max(1), 3, flags_of_reservation(), -1, 0) };
    assert!(p as isize != -1, "mmap of {bytes} bytes failed");
    // A crash should not write all of this to a core file. And where all get huge pages without asking, threads that
    // write to the same new one at once would each clear one, and throw away all but one.
    if bytes >= 64 << 20 {
        hint(p as usize, bytes, Hint::NoDump);
        hint(p as usize, bytes, Hint::SmallPages);
    }
    Stretch { p: p as *mut u8, n: bytes }
}

/// No page is larger.
pub const PAGE: usize = 1 << 16;
/// Zeroing one huge page costs about as much as this many bytes' worth of faults on small ones.
const SMALL: usize = 256 << 10;
#[cfg(target_os = "linux")]
extern "C" {
    fn madvise(a: *mut c_void, l: usize, advice: i32) -> i32;
}
/// What Linux may do with pages: all of these leave alone what is in memory.
#[derive(Clone, Copy)]
#[repr(i32)]
enum Hint {
    HugePages = 14,  // MADV_HUGEPAGE
    SmallPages = 15, // MADV_NOHUGEPAGE
    NoDump = 16,     // MADV_DONTDUMP
    /// It will be written at once.
    Written = 23, // MADV_POPULATE_WRITE
}
/// Only a hint: failure is fine, and other systems are not told.
#[inline]
fn hint(p: usize, n: usize, what: Hint) {
    #[cfg(target_os = "linux")]
    // SAFETY: whatever memory that is, no byte of it changes, and what is not mapped is an error.
    unsafe {
        madvise(p as *mut c_void, n, what as i32);
    }
    let _ = (p, n, what);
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
        // SAFETY: a switch of this process, no memory.
        unsafe {
            prctl(41, !on as u64, 0u64, 0u64, 0u64);
        }
    } // PR_SET_THP_DISABLE; may fail
    let _ = on;
}
/// One thread will fill these `n` bytes, front to back. On Linux it gets the pages at once, huge ones where a whole one
/// fits.
pub fn will_fill(l: Stretch, n: usize) {
    #[cfg(target_os = "linux")]
    if n >= HUGE {
        let p = l.p as usize;
        let s = p.next_multiple_of(HUGE);
        hint(s, (p + n - s) & !(HUGE - 1), Hint::HugePages);
        return;
    }
    l.soon_used(0, n);
}
/// Several threads will write all of these stretches of memory, each of them everywhere. On Linux they first get the
/// pages, each thread its own part: faults of several threads close to each other wait for one another, and on a huge
/// page each clears one and all but one are thrown away.
pub fn all_used(threads: usize, l: &[Stretch]) {
    if cfg!(target_os = "linux") && threads > 1 {
        let mut parts = vec![];
        for all in l {
            let (mut s, e) = (all.p as usize, all.p as usize + all.n);
            let (a, b) = (s.next_multiple_of(HUGE), e & !(HUGE - 1));
            if a < b {
                hint(a, b - a, Hint::HugePages);
            }
            while s < e {
                let t = e.min((s + 1).next_multiple_of(HUGE));
                parts.push((s, t));
                s = t;
            }
        }
        crate::par::map(threads, parts.len(), |_| (), |_, i| written_soon(parts[i].0, parts[i].1 - parts[i].0));
    }
}
/// Like `reserve`, for memory filled front to back, of which about the first `sure` bytes will certainly be written.
/// Linux backs it with huge pages: one fault per 2 MB instead of 512. If it is not known whether enough gets used to
/// pay for one, the first `SMALL` bytes stay on small pages. (Advising more than gets used costs more than it saves.)
pub fn reserve_sure(bytes: usize, sure: usize) -> Stretch {
    reserve_more(0, bytes, sure, 0)
}
/// The same with `more` bytes behind it that will hardly ever be used, and `front` before it, a multiple of `PAGE`,
/// that something else fills. Returns the start of all.
pub fn reserve_more(front: usize, bytes: usize, sure: usize, more: usize) -> Stretch {
    #[cfg(target_os = "linux")]
    {
        let small = if sure >= 2 * SMALL { 0 } else { SMALL };
        if bytes >= HUGE + small {
            let n = if sure >= HUGE { sure } else { bytes - small } & !(HUGE - 1);
            let all = reserve(front + bytes + more + HUGE);
            let skipped = (all.p as usize + front + small).next_multiple_of(HUGE) - (all.p as usize + front + small);
            hint(all.p as usize + skipped + front + small, n, Hint::HugePages);
            return all.cut(skipped, front + bytes + more);
        }
    }
    let _ = sure;
    reserve(front + bytes + more)
}

/// Maps a file read-only at offset `at`, a multiple of `PAGE`, of `size` bytes, of which the rest reads as zeros and
/// can be written to from the next multiple of `PAGE` on. Pages are faulted in by whoever touches them first, which
/// moves the cost of reading into the parallel lexer. The file must not be truncated while the compiler runs. Returns
/// all of it and the length of the file.
pub fn map_file(path: &str, at: usize, size: usize) -> std::io::Result<(Stretch, usize)> {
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
    let all = at_huge(size);
    if len != 0 {
        // PROT_READ, MAP_PRIVATE | MAP_FIXED (over our own reservation)
        // SAFETY: over a part of what was just reserved.
        let q = unsafe { mmap(all.at(at, len) as *mut c_void, len, 1, 2 | 0x10, f.as_raw_fd(), 0) };
        if q as isize == -1 {
            return Err(std::io::Error::last_os_error());
        }
    }
    Ok((all, len))
}

/// A reservation that begins where a huge page can.
fn at_huge(size: usize) -> Stretch {
    let all = reserve(size + HUGE);
    all.cut((all.p as usize).next_multiple_of(HUGE) - all.p as usize, size)
}
/// The same for text that is in memory.
pub fn copied(t: &[u8], at: usize, size: usize) -> (Stretch, usize) {
    let all = at_huge(size);
    all.put(at, t);
    (all, t.len())
}
/// `n` bytes of a file from `at` on, to read.
pub fn map_shared(f: &std::fs::File, at: u64, n: usize) -> std::io::Result<&'static [u8]> {
    use std::os::fd::AsRawFd;
    // SAFETY: new memory, wherever the system likes.
    let p = unsafe { mmap(std::ptr::null_mut(), n, 1, 2, f.as_raw_fd(), at as i64) };
    if p as isize == -1 {
        return Err(std::io::Error::last_os_error());
    }
    // Of a file any part may have been read.
    for at in (0..n).step_by(64 << 20) {
        FILES.add(p as usize + at, (n - at).min(64 << 20));
    }
    Ok(Stretch { p: p as *mut u8, n }.own())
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
pub fn lend(bytes: usize) -> Stretch {
    let n = bytes.max(1 << 20).next_power_of_two();
    let old = LENT.lock().unwrap().get_mut(&n).and_then(|l| l.pop());
    Stretch { p: old.map_or_else(|| reserve(n).p, |p| p as *mut u8), n: bytes }
}
/// Returns what `lend` has given. Nobody may use it any more.
pub fn hand_back(l: Stretch) {
    let (p, n) = (l.p, l.n.max(1 << 20).next_power_of_two());
    // Else it stays as it is, and is not used again.
    if empty(p, n) {
        LENT.lock().unwrap().entry(n).or_default().push(p as usize);
    }
}
/// So many rows, all 0 at first, for as long as the process runs. What has never been touched takes no memory.
pub fn rows<T: Zeroed>(n: usize) -> &'static [T] {
    all(reserve(n * std::mem::size_of::<T>()))
}
/// The same for all compilations of this process, see `give_back`.
pub fn kept_rows<T: Zeroed>(n: usize) -> &'static [T] {
    all(reserve_kept(n * std::mem::size_of::<T>()))
}
/// The rows of new memory.
pub fn all<T: Zeroed>(l: Stretch) -> &'static [T] {
    const { assert!(!std::mem::needs_drop::<T>() && std::mem::align_of::<T>() <= PAGE) };
    // SAFETY: new memory of the system is all 0, a value of `T`, begins at a page, and nobody else has it.
    unsafe { std::slice::from_raw_parts(l.p as *const T, l.n / std::mem::size_of::<T>()) }
}
/// Rows, all 0 at first, whose memory is lent and goes back when this is dropped.
pub struct Lent<T: Zeroed>(Stretch, PhantomData<T>);
impl<T: Zeroed> Lent<T> {
    pub fn new(n: usize) -> Self {
        const { assert!(!std::mem::needs_drop::<T>() && std::mem::align_of::<T>() <= PAGE) };
        Lent(lend(n * std::mem::size_of::<T>()), PhantomData)
    }
}
impl<T: Zeroed> Deref for Lent<T> {
    type Target = [T];
    #[inline(always)]
    fn deref(&self) -> &[T] {
        // SAFETY: `lend` gave so much, all 0, which is a value of `T`, and nobody else has it until `drop`.
        unsafe { std::slice::from_raw_parts(self.0.p as *const T, self.0.n / std::mem::size_of::<T>()) }
    }
}
impl<T: Zeroed> Drop for Lent<T> {
    fn drop(&mut self) {
        hand_back(self.0);
    }
}
/// Gives back the memory of a reservation, but not its addresses. What is read there next is 0, if this worked.
fn empty(p: *mut u8, n: usize) -> bool {
    #[cfg(target_os = "linux")]
    // SAFETY: nobody has a reference to it, see `hand_back`.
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
pub fn reserve_kept(bytes: usize) -> Stretch {
    let p = reserve_one(bytes);
    MAPS.add(p.p as usize | KEPT, bytes);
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
                                                           // SAFETY: nobody uses it any more, as the caller says.
                let p = unsafe { mmap(start as *mut c_void, n, 0, flags, -1, 0) };
                assert!(p as usize == start, "cannot give back {n} bytes");
            } else {
                // SAFETY: as above.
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
            // SAFETY: it takes a fn.
            unsafe { atexit(let_go) };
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
                    // SAFETY: the process ends, and no worker touches any of it: see above.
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
                    // SAFETY: as above.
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
