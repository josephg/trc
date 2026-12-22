//! Memory primitives. Everything large lives in reserved virtual memory: arrays never move, never
//! copy on growth, and only pay for the pages they touch.
use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::ops::{Deref, Index};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering::*};

extern "C" {
    fn mmap(a: *mut c_void, l: usize, p: i32, f: i32, fd: i32, o: i64) -> *mut c_void;
}

pub fn reserve(bytes: usize) -> *mut u8 {
    let flags = if cfg!(target_os = "macos") { 0x1002 | 0x40 } else { 0x22 | 0x4000 }; // PRIVATE|ANON|NORESERVE
    let p = unsafe { mmap(std::ptr::null_mut(), bytes.max(1), 3, flags, -1, 0) };
    assert!(p as isize != -1, "mmap of {bytes} bytes failed");
    p as *mut u8
}

/// Like `reserve`, for memory of which about the first `sure` bytes will certainly be written. Linux backs that
/// part with huge pages: one fault per 2 MB instead of 512. (Advising more than gets used costs more than it saves.)
pub fn reserve_sure(bytes: usize, sure: usize) -> *mut u8 {
    #[cfg(target_os = "linux")]
    {
        extern "C" { fn madvise(a: *mut c_void, l: usize, advice: i32) -> i32; }
        const HUGE: usize = 2 << 20;
        if sure >= HUGE {
            let p = reserve(bytes + HUGE);
            unsafe {
                let p = p.add(p.align_offset(HUGE));
                madvise(p as *mut c_void, sure & !(HUGE - 1), 14); // MADV_HUGEPAGE; only a hint, so failure is fine
                return p;
            }
        }
    }
    let _ = sure;
    reserve(bytes)
}

/// Maps a file read-only, followed by at least `pad` zero bytes. Pages are faulted in by whoever
/// touches them first, which moves the cost of reading into the parallel lexer. The file must not
/// be truncated while the compiler runs.
pub fn map_file(path: &str, pad: usize) -> std::io::Result<(&'static [u8], usize)> {
    use std::os::fd::AsRawFd;
    let f = std::fs::File::open(path)?;
    let md = f.metadata()?;
    if !md.is_file() { return Err(std::io::Error::other("not a regular file")); }
    let len = md.len() as usize;
    let p = reserve(len + pad + (1 << 16));
    if len != 0 {
        // PROT_READ, MAP_PRIVATE | MAP_FIXED (over our own reservation)
        let q = unsafe { mmap(p as *mut c_void, len, 1, 2 | 0x10, f.as_raw_fd(), 0) };
        if q as isize == -1 { return Err(std::io::Error::last_os_error()); }
    }
    // The rest of the file's last page reads as zeros, and the reservation continues after it.
    Ok((unsafe { std::slice::from_raw_parts(p, len + pad) }, len))
}

/// Append-only array with a stable address. `push` needs external synchronisation; reads of
/// published elements are free.
pub struct VArr<T> {
    ptr: *mut T,
    len: AtomicUsize,
    cap: usize,
}
unsafe impl<T> Sync for VArr<T> {}
unsafe impl<T> Send for VArr<T> {}
impl<T: Copy> VArr<T> {
    /// For arrays that are filled front to back and may get large: on Linux everything after the first 2 MB uses huge
    /// pages, so at most one is touched in vain, and only once 512 small ones were needed anyway.
    pub fn large(cap: usize) -> Self {
        const HUGE: usize = 2 << 20;
        let p = reserve(cap * std::mem::size_of::<T>() + HUGE);
        #[cfg(target_os = "linux")]
        unsafe {
            extern "C" { fn madvise(a: *mut c_void, l: usize, advice: i32) -> i32; }
            let q = p.add(HUGE);
            madvise(q.add(q.align_offset(HUGE)) as *mut c_void, (cap * std::mem::size_of::<T>()).saturating_sub(HUGE) & !(HUGE - 1), 14);
        }
        VArr { ptr: p as *mut T, len: AtomicUsize::new(0), cap }
    }
    pub fn new(cap: usize) -> Self {
        VArr { ptr: reserve(cap * std::mem::size_of::<T>()) as *mut T, len: AtomicUsize::new(0), cap }
    }
    #[inline]
    pub fn len(&self) -> usize {
        self.len.load(Acquire)
    }
    #[inline]
    pub fn push(&self, v: T) -> u32 {
        let n = self.len.load(Relaxed);
        assert!(n < self.cap, "table full");
        unsafe { self.ptr.add(n).write(v) };
        self.len.store(n + 1, Release);
        n as u32
    }
    /// Appends a run of elements. Safe to call from several threads as long as nobody uses `push`.
    pub fn extend(&self, v: &[T]) -> u32 {
        let n = self.len.fetch_add(v.len(), AcqRel);
        assert!(n + v.len() <= self.cap, "table full");
        unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), self.ptr.add(n), v.len()) };
        n as u32
    }
    /// Claims `n` consecutive elements, to be written by the caller. Thread-safe like `extend`.
    pub fn alloc(&self, n: usize) -> *mut T {
        let i = self.len.fetch_add(n, AcqRel);
        assert!(i + n <= self.cap, "table full");
        unsafe { self.ptr.add(i) }
    }
    #[inline]
    pub fn set(&self, i: usize, v: T) {
        debug_assert!(i < self.cap);
        unsafe { self.ptr.add(i).write(v) }
    }
    #[inline]
    #[allow(clippy::mut_from_ref)]
    pub fn at(&self, i: usize) -> &mut T {
        debug_assert!(i < self.len());
        unsafe { &mut *self.ptr.add(i) }
    }
    pub fn slice(&self, s: usize, n: usize) -> &[T] {
        debug_assert!(s + n <= self.len());
        unsafe { std::slice::from_raw_parts(self.ptr.add(s), n) }
    }
    pub fn set_len(&self, n: usize) {
        assert!(n <= self.cap);
        self.len.store(n, Release)
    }
    #[inline]
    pub fn raw_get(&self, i: u32) -> T {
        debug_assert!((i as usize) < self.cap);
        unsafe { *self.ptr.add(i as usize) }
    }
    /// `set` for values that other threads look for without a lock: they see (with `read`) the whole value, and all that was written before it.
    #[inline]
    pub fn publish(&self, i: usize, v: T) {
        debug_assert!(i < self.cap);
        const { assert!(std::mem::align_of::<T>() == std::mem::size_of::<T>()) };
        unsafe { match std::mem::size_of::<T>() { 4 => (*(self.ptr.add(i) as *const AtomicU32)).store(std::mem::transmute_copy(&v), Release), 8 => (*(self.ptr.add(i) as *const AtomicU64)).store(std::mem::transmute_copy(&v), Release), _ => unreachable!() } }
    }
    #[inline]
    pub fn read(&self, i: u32) -> T {
        debug_assert!((i as usize) < self.cap);
        let p = unsafe { self.ptr.add(i as usize) };
        unsafe { match std::mem::size_of::<T>() { 4 => std::mem::transmute_copy(&(*(p as *const AtomicU32)).load(Acquire)), 8 => std::mem::transmute_copy(&(*(p as *const AtomicU64)).load(Acquire)), _ => unreachable!() } }
    }
    pub fn raw(&self) -> *mut T {
        self.ptr
    }
}
impl<T> Index<usize> for VArr<T> {
    type Output = T;
    #[inline]
    fn index(&self, i: usize) -> &T {
        debug_assert!(i < self.len.load(Relaxed));
        unsafe { &*self.ptr.add(i) }
    }
}

/// Phase-disciplined shared cell: written only in serial phases.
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

#[inline]
pub fn mix(a: u64, b: u64) -> u64 {
    let r = (a as u128) * (b as u128);
    (r as u64) ^ ((r >> 64) as u64)
}

/// Runs `f(worker)` on `n` threads (inline when n == 1).
pub fn par(n: usize, f: impl Fn(usize) + Sync) {
    if n <= 1 {
        return f(0);
    }
    std::thread::scope(|s| {
        for i in 1..n {
            let f = &f;
            std::thread::Builder::new().stack_size(64 << 20).spawn_scoped(s, move || f(i)).unwrap();
        }
        f(0);
    });
}
