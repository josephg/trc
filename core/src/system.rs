//! What the compiler asks of the system and the standard library has no fn for, but for memory (memory.rs) and crashes
//! (crash.rs). Each call is within a safe fn.
use std::os::fd::AsRawFd;
#[cfg(target_os = "linux")]
use std::sync::atomic::{AtomicUsize, Ordering::*};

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
            std::hint::black_box(l[0]);
        }
        f.write_all(b)
    })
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
    // SAFETY: both take two numbers of 64 bits.
    unsafe {
        if getrlimit(files, &mut l) == 0 {
            // The Mac refuses more than its `OPEN_MAX`.
            let most = if cfg!(target_os = "macos") { 10240 } else { u64::MAX };
            l[0] = l[0].max(l[1].min(most));
            setrlimit(files, &l);
        }
    }
}
/// Says why the program ends if a page of a mapped file cannot be had. On tmpfs that happens also for a hole that is
/// only read, if no memory is left for it.
#[cfg(target_os = "linux")]
pub fn no_page() {
    extern "C" {
        fn signal(s: i32, f: extern "C" fn(i32)) -> usize;
        fn write(f: i32, p: *const std::ffi::c_void, n: usize) -> isize;
        fn _exit(c: i32) -> !;
    }
    extern "C" fn tell(_: i32) {
        let t = "error: cannot read a page of a file: it has become shorter, or its disk, or the memory for temporary \
            files, is full\n";
        static SAID: AtomicUsize = AtomicUsize::new(0);
        while SAID.swap(1, Relaxed) != 0 {
            std::hint::spin_loop();
        }
        // SAFETY: what a handler of a signal may call; the text is there.
        unsafe {
            write(2, t.as_ptr().cast(), t.len());
            _exit(1)
        }
    }
    // SAFETY: `tell` uses nothing of the program that was interrupted.
    unsafe { signal(7, tell) }; // SIGBUS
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
    // SAFETY: a second number for an open file.
    let f = unsafe { fcntl(2, DUPFD, 500) };
    if f >= 0 {
        // SAFETY: that one, which only this knows.
        unsafe { close(f) };
    }
}
/// Gives back the place on the disk for these parts of a file (start, length), which were not written. Only macOS has
/// to be told; and whether it does it does not matter.
pub fn punch(_f: &std::fs::File, _l: &[(usize, usize)]) {
    #[cfg(target_os = "macos")]
    for &(at, n) in _l {
        extern "C" {
            fn fcntl(f: i32, cmd: i32, ...) -> i32;
        }
        // F_PUNCHHOLE: two words of 32 bits that are zero, start, length.
        // SAFETY: the file is open, and the call reads three numbers.
        unsafe {
            fcntl(_f.as_raw_fd(), 99, &[0, at as i64, n as i64] as *const [i64; 3]);
        }
    }
}
/// The user this process acts for.
pub fn user() -> u32 {
    extern "C" {
        fn geteuid() -> u32;
    }
    // SAFETY: it asks for a number and cannot fail.
    unsafe { geteuid() }
}
/// Reading and writing there gives `WouldBlock` in place of waiting.
pub fn never_waits(f: &impl AsRawFd) {
    extern "C" {
        fn fcntl(f: i32, c: i32, ...) -> i32;
    }
    const GET: i32 = 3;
    const SET: i32 = 4;
    const NOWAIT: i32 = if cfg!(target_os = "linux") { 0x800 } else { 4 };
    // SAFETY: the file is open; only its flags change.
    unsafe { fcntl(f.as_raw_fd(), SET, fcntl(f.as_raw_fd(), GET) | NOWAIT) };
}
/// Programs that this one starts have it open, too. Did that work?
pub fn inherited(f: &impl AsRawFd) -> bool {
    extern "C" {
        fn fcntl(f: i32, what: i32, ...) -> i32;
    }
    const SET_FLAGS: i32 = 2;
    // SAFETY: the file is open; only its flags change.
    unsafe { fcntl(f.as_raw_fd(), SET_FLAGS, 0) == 0 }
}
/// Waits, not longer than `time`, until there is something to read from the first or the second can be written.
/// `None`: neither, or a signal came. Else: is there something to read?
pub fn ready(
    from: &impl AsRawFd,
    to: Option<&impl AsRawFd>,
    time: std::time::Duration,
) -> std::io::Result<Option<bool>> {
    #[cfg(target_os = "linux")]
    type Nfds = u64;
    #[cfg(not(target_os = "linux"))]
    type Nfds = u32;
    #[repr(C)]
    struct Poll {
        fd: i32,
        want: i16,
        got: i16,
    }
    extern "C" {
        fn poll(p: *mut Poll, n: Nfds, ms: i32) -> i32;
    }
    const IN: i16 = 1;
    const OUT: i16 = 4;
    let mut p = [
        Poll { fd: from.as_raw_fd(), want: IN, got: 0 },
        // One that is negative is left out.
        Poll { fd: to.map_or(-1, |f| f.as_raw_fd()), want: OUT, got: 0 },
    ];
    // SAFETY: two rows, as it is told.
    let n = unsafe { poll(p.as_mut_ptr(), 2, time.as_millis().clamp(1, 1 << 30) as i32) };
    if n < 0 {
        let e = std::io::Error::last_os_error();
        return if e.kind() == std::io::ErrorKind::Interrupted {
            Ok(None)
        } else {
            Err(e)
        };
    }
    Ok((n > 0).then_some(p[0].got != 0))
}
/// How many of the pages of this memory are there, for `PROJECT_MEMORY`.
#[cfg(target_os = "linux")]
pub fn pages_there(l: crate::memory::Stretch) -> usize {
    extern "C" {
        fn mincore(a: *mut u8, n: usize, v: *mut u8) -> i32;
    }
    let (s, e) = (l.start() as usize & !4095, (l.start() as usize + l.len()).next_multiple_of(4096));
    let mut v = vec![0u8; (e - s) / 4096];
    // SAFETY: it only looks, and writes a byte for each page.
    unsafe { mincore(s as *mut u8, e - s, v.as_mut_ptr()) };
    v.iter().filter(|x| **x & 1 != 0).count()
}
/// Is there a library with this name for the loader? Those of a Mac are in a cache, and not in files.
#[cfg(target_os = "macos")]
pub fn is_library(name: &str) -> bool {
    extern "C" {
        fn dlopen_preflight(p: *const std::ffi::c_char) -> bool;
    }
    let name = std::ffi::CString::new(name).unwrap_or_default();
    // SAFETY: the text ends with a zero, as each `CString`.
    unsafe { dlopen_preflight(name.as_ptr()) }
}
/// Has libSystem something with this name?
#[cfg(target_os = "macos")]
pub fn in_libsystem(name: &str) -> bool {
    use std::ffi::{c_char, c_int, c_void};
    extern "C" {
        fn dlopen(path: *const c_char, mode: c_int) -> *mut c_void;
        fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
    }
    const RTLD_LAZY: c_int = 1;
    const RTLD_NOLOAD: c_int = 0x10;
    let Ok(name) = std::ffi::CString::new(name) else {
        return false;
    };
    // SAFETY: both get strings that end; this program has libSystem itself, so nothing is loaded.
    unsafe {
        let library = dlopen(c"/usr/lib/libSystem.B.dylib".as_ptr(), RTLD_LAZY | RTLD_NOLOAD);
        library.is_null() || !dlsym(library, name.as_ptr()).is_null()
    }
}
