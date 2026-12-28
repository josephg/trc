//! What is said when the compiler touches memory that is not there. A table that is read with a wrong number does that
//! only now and then, as it depends on what lies behind the table; so one message has to be enough to find the place:
//! the offset into the code, for `addr2line` with the same build, and the command. With `DERUST_STRICT`, as in all
//! tests, `addr2line` or `atos` is asked at once, because the build is often gone afterwards.
//!  In the handler only calls that are allowed there: no memory is taken, and no lock but that of the loader, by
//! `dladdr`; `alarm` is for that one.
use crate::told::ToldRef;
use std::ffi::{c_void, CString};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering::Relaxed};
use std::sync::OnceLock;

/// What a system has of `struct sigaction`, and where things are in what a handler gets.
#[cfg(target_os = "linux")]
mod system {
    #[repr(C)]
    pub struct Action {
        pub handler: Option<super::Handler>,
        pub mask: [u64; 16],
        pub flags: i32,
        pub restorer: usize,
    }
    pub const NONE: Action = Action { handler: None, mask: [0; 16], flags: 0, restorer: 0 };
    /// `SA_SIGINFO | SA_ONSTACK`: the stack may be what is full.
    pub const FLAGS: i32 = 4 | 0x0800_0000;
    pub const SIGNALS: [i32; 1] = [11];
    pub const ADDRESS: usize = 16;
    /// The place in the code, and the stack pointer.
    ///
    /// # Safety
    /// `context` is what a handler of a signal gets.
    pub unsafe fn place(context: *const u8) -> (usize, usize) {
        let (ip, sp) = if cfg!(target_arch = "x86_64") {
            (168, 160)
        } else {
            (440, 432)
        };
        // SAFETY: the registers are there in a `ucontext_t`.
        unsafe { (*(context.add(ip) as *const usize), *(context.add(sp) as *const usize)) }
    }
    pub const LOOK_UP: [&std::ffi::CStr; 3] = [c"addr2line", c"-Cfipe", c""];
}
#[cfg(target_os = "macos")]
mod system {
    #[repr(C)]
    pub struct Action {
        pub handler: Option<super::Handler>,
        pub mask: u32,
        pub flags: i32,
    }
    pub const NONE: Action = Action { handler: None, mask: 0, flags: 0 };
    pub const FLAGS: i32 = 0x40 | 1;
    /// It may also be SIGBUS there.
    pub const SIGNALS: [i32; 2] = [11, 10];
    pub const ADDRESS: usize = 24;
    /// # Safety
    /// As above.
    pub unsafe fn place(context: *const u8) -> (usize, usize) {
        let (ip, sp) = if cfg!(target_arch = "x86_64") {
            (144, 72)
        } else {
            (272, 264)
        };
        // SAFETY: a `ucontext_t` has a pointer to the registers there.
        unsafe {
            let m = *(context.add(48) as *const *const u8);
            (*(m.add(ip) as *const usize), *(m.add(sp) as *const usize))
        }
    }
    pub const LOOK_UP: [&std::ffi::CStr; 3] = [c"atos", c"-offset", c"-o"];
}
use system::{Action, ADDRESS, FLAGS, LOOK_UP, NONE, SIGNALS};

type Handler = extern "C" fn(i32, *const u8, *const u8);
unsafe extern "C" {
    fn sigaction(signal: i32, new: *const Action, old: *mut Action) -> i32;
    fn write(f: i32, p: *const c_void, n: usize) -> isize;
    fn open(path: *const i8, flags: i32, ...) -> i32;
    fn dup2(from: i32, to: i32) -> i32;
    fn fork() -> i32;
    fn execvp(file: *const i8, args: *const *const i8) -> i32;
    fn waitpid(pid: i32, status: *mut i32, options: i32) -> i32;
    fn alarm(seconds: u32) -> u32;
    fn _exit(code: i32) -> !;
    fn dladdr(address: *const c_void, found: *mut Object) -> i32;
}

/// `Dl_info`: the program or library that an address is in.
#[repr(C)]
struct Object {
    file: *const i8,
    start: usize,
    symbol: *const i8,
    symbol_at: usize,
}
/// Where the program or library begins that has `address`.
fn start_of(address: usize) -> usize {
    let mut found = Object { file: std::ptr::null(), start: 0, symbol: std::ptr::null(), symbol_at: 0 };
    // SAFETY: it looks for the address in its lists, and writes four words.
    unsafe { dladdr(address as *const c_void, &mut found) };
    found.start
}

/// The arguments of the compiler.
static ARGS: OnceLock<&[String]> = OnceLock::new();
/// Only with `DERUST_STRICT`: the file of the compiler, whether to crash, and the file for crashes if one is named.
static PROGRAM: OnceLock<CString> = OnceLock::new();
static TOUCH: AtomicBool = AtomicBool::new(false);
static NOTES: OnceLock<CString> = OnceLock::new();
/// The handler of Rust's library, which knows whether a stack is full.
static LIBRARY: OnceLock<Handler> = OnceLock::new();

/// What is written instead if there is a crash: the crate has an error that is known already.
static KNOWN: ToldRef<String> = ToldRef::NOTHING;

/// From here on a crash ends the compiler as if it had told `text`, the error that is known, and one line more says
/// that it crashed. For a lenient go, in which much is not as it should be.
#[cold]
pub fn tell_instead(text: String) {
    KNOWN.set(Box::leak(Box::new(text)));
}

/// Another build begins, of which no error is known.
pub fn forget() {
    KNOWN.forget();
}
/// From here on a crash is explained. Costs two calls of the system.
pub fn explain(args: &'static [String]) {
    let _ = ARGS.set(args);
    let new = Action { handler: Some(handler), flags: FLAGS, ..NONE };
    for s in SIGNALS {
        let old = listen(s, &new);
        // `None` and `1` stand for no handler.
        if let Some(library) = old.handler.filter(|h| s == SIGNALS[0] && *h as usize != 1) {
            let _ = LIBRARY.set(library);
        }
    }
    if TOUCH.load(Relaxed) {
        touch();
    }
}
/// Sets what happens at a signal, and returns what did before.
fn listen(signal: i32, new: &Action) -> Action {
    let mut old = NONE;
    // SAFETY: both are as the system has them, see `system`, and `handler` is made for this.
    unsafe { sigaction(signal, new, &mut old) };
    old
}
/// The place in the code is to be looked up, and the crash noted in the file `notes`, if that is a path. `touch` asks
/// for a crash.
pub fn look_up(notes: &str) {
    if let Some(p) = std::env::current_exe().ok().as_ref().and_then(|p| p.to_str()) {
        let _ = CString::new(p).map(|p| PROGRAM.set(p));
    }
    if notes == "touch" {
        TOUCH.store(true, Relaxed);
    }
    if notes.contains('/') {
        let _ = CString::new(notes).map(|p| NOTES.set(p));
    }
}

/// What this file is about, for its test.
#[cold]
#[inline(never)]
fn touch() {
    // SAFETY: none: this is to crash.
    unsafe {
        std::ptr::read_volatile(0x7000_1000 as *const u8);
    }
}

struct Out(i32);
impl Out {
    fn text(&self, s: &str) {
        // SAFETY: the text is there; `write` is allowed in a handler.
        unsafe {
            write(self.0, s.as_ptr() as *const c_void, s.len());
        }
    }
    fn hex(&self, n: usize) {
        let mut b = [0; 20];
        self.text(hex(n, &mut b));
    }
}
/// `n` as `0x..`, with a zero behind it for C.
fn hex(n: usize, b: &mut [u8; 20]) -> &str {
    let digits = (n.max(1).ilog2() / 4 + 1) as usize;
    b[..2].copy_from_slice(b"0x");
    for i in 0..digits {
        b[2 + i] = b"0123456789abcdef"[n >> (4 * (digits - 1 - i)) & 15];
    }
    std::str::from_utf8(&b[..2 + digits]).unwrap_or("")
}

extern "C" fn handler(signal: i32, info: *const u8, context: *const u8) {
    static SAID: AtomicUsize = AtomicUsize::new(0);
    // SAFETY: a `siginfo_t` has the address there, for these signals.
    let address = unsafe { *(info.add(ADDRESS) as *const usize) };
    // SAFETY: it is that of a signal.
    let (ip, sp) = unsafe { system::place(context) };
    // A stack that is full ends at the page that is touched.
    if let Some(library) = LIBRARY.get().filter(|_| address.abs_diff(sp) < 1 << 20) {
        if SAID.swap(1, Relaxed) == 0 {
            full_stack();
        }
        return library(signal, info, context);
    }
    if SAID.swap(1, Relaxed) != 0 {
        loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
        }
    }
    // Whatever goes wrong from here on, the program ends.
    for s in SIGNALS {
        listen(s, &NONE);
    }
    // SAFETY: it only sets a clock.
    unsafe { alarm(20) };
    let start = start_of(ip);
    let place = (start != 0 && start == start_of(handler as *const () as usize)).then(|| ip - start);
    let is_known = tell_known();
    if !is_known {
        say(&Out(2), "\nerror: internal compiler error: ", address, place);
    } else {
        say(&Out(2), "error: the compiler crashed while it looked for other errors: ", address, place);
    }
    if let Some(f) = notes() {
        say(&f, "CRASH ", address, place);
        name(f.0, place);
    }
    name(2, place);
    if is_known {
        leave(1)
    }
    // The same happens again when this returns, and ends the program as if nobody had listened.
}
/// Ends the compiler without a word to anybody: other threads may still be at work, and hold what the usual way asks
/// for.
pub fn leave(code: i32) -> ! {
    // SAFETY: the process ends, and nothing of it runs any more.
    unsafe { _exit(code) }
}
/// Writes the error that is known. Was there one?
pub fn tell_known() -> bool {
    let known = KNOWN.get();
    if let Some(text) = known {
        Out(2).text(text);
    }
    known.is_some()
}
/// The file for crashes, if one is named.
fn notes() -> Option<Out> {
    const APPEND: i32 = if cfg!(target_os = "linux") {
        1 | 0x400 | 0x40
    } else {
        1 | 8 | 0x200
    };
    let file = NOTES.get()?;
    // SAFETY: the name ends with a zero, as each `CString`.
    let f = unsafe { open(file.as_ptr().cast(), APPEND, 0o644) };
    (f >= 0).then_some(Out(f))
}
/// The library tells of a full stack and ends the program. Beside an error that is known that error is told, and this
/// is one line more.
fn full_stack() {
    const FULL: &str = concat!("the stack is full, build ", env!("DERUST_ID"), "\n   ");
    if let Some(f) = notes() {
        f.text("CRASH ");
        f.text(FULL);
        command(&f);
    }
    if tell_known() {
        Out(2).text("error: the compiler crashed while it looked for other errors: ");
        Out(2).text(FULL);
        command(&Out(2));
        leave(1)
    }
}
/// The arguments of the compiler, up to the end of the line.
fn command(to: &Out) {
    for a in ARGS.get().copied().unwrap_or_default() {
        to.text(" ");
        to.text(a);
    }
    to.text("\n");
}
fn say(to: &Out, what: &str, address: usize, place: Option<usize>) {
    to.text(what);
    to.text("memory was touched that is not there, at ");
    to.hex(address);
    if let Some(place) = place {
        to.text(", by the code at derust+");
        to.hex(place);
    } else {
        to.text(", by code that is not the compiler's");
    }
    to.text(concat!(", build ", env!("DERUST_ID"), "\n   "));
    command(to);
}
/// Has another program write which fn that is, to the file `to`.
fn name(to: i32, place: Option<usize>) {
    let Some((program, place)) = PROGRAM.get().map(|p| p.as_ptr() as *const i8).zip(place) else {
        return;
    };
    let mut b = [0; 20];
    let place = hex(place, &mut b).as_ptr() as *const i8;
    let [tool, option, before] = LOOK_UP.map(|s| s.as_ptr() as *const i8);
    let args = if cfg!(target_os = "linux") {
        [tool, option, program, place, std::ptr::null(), std::ptr::null()]
    } else {
        [tool, option, before, program, place, std::ptr::null()]
    };
    // SAFETY: the texts end with a zero and the list with a null, and the child calls only what a handler may.
    unsafe {
        match fork() {
            0 => {
                dup2(to, 1);
                execvp(tool, args.as_ptr());
                _exit(127)
            }
            -1 => {}
            child => {
                waitpid(child, &mut 0, 0);
            }
        }
    }
}
