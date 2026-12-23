// How a panic gets up the stack, after library/panic_unwind/src/gcc.rs and library/std/src/panicking.rs of Rust (Copyright (c) The Rust Project Contributors, MIT or
// Apache-2.0). The linker makes `attempt`, and the code around `main`, which calls `__unwind_main`. Design: docs/design/unwind.md. Fns with `__` in front are known to the compiler.
pub mod unwind_ {
    use crate::{any::Any, boxed::Box, mem::ManuallyDrop, panic::{Location, UnwindSafe}, string::String};
    /// Comes back in a program in which nobody catches a panic or hears of it; else the linker puts `__unwind_begin` in its place.
    pub(crate) unsafe fn begin(message: &crate::fmt::Arguments<'_>, at: &Location<'static>) {}
    fn as_str<'a>(p: &'a (dyn Any + Send)) -> Option<&'a str> { if let Some(s) = p.downcast_ref::<&'static str>() { Some(s) } else if let Some(s) = p.downcast_ref::<String>() { Some(s) } else { None } }
    /// Calls `f(data)`. If that panics, calls `caught(data, exception)` and returns true.
    unsafe fn attempt(f: unsafe fn(*mut u8), data: *mut u8, caught: unsafe fn(*mut u8, *mut u8)) -> bool { unsafe { f(data); } false }
    union Data<F, R> { f: ManuallyDrop<F>, r: ManuallyDrop<R>, p: ManuallyDrop<Box<dyn Any + Send>> }
    pub fn catch_unwind<F: FnOnce() -> R + UnwindSafe, R>(f: F) -> Result<R, Box<dyn Any + Send + 'static>> {
        unsafe fn run<F: FnOnce() -> R, R>(d: *mut u8) { unsafe { let d = d as *mut Data<F, R>; let f = ManuallyDrop::take(&mut (*d).f); (*d).r = ManuallyDrop::new(f()); } }
        unsafe fn caught<F: FnOnce() -> R, R>(d: *mut u8, e: *mut u8) { unsafe { (*(d as *mut Data<F, R>)).p = ManuallyDrop::new(imp::payload(e)); } }
        unsafe {
            let mut d = Data::<F, R> { f: ManuallyDrop::new(f) };
            if attempt(run::<F, R>, &raw mut d as *mut u8, caught::<F, R>) { Err(ManuallyDrop::into_inner(d.p)) } else { Ok(ManuallyDrop::into_inner(d.r)) }
        }
    }
    pub fn resume_unwind(payload: Box<dyn Any + Send>) -> ! { imp::resume(payload) }
    #[track_caller] pub fn panic_any<M: 'static + Any + Send>(msg: M) -> ! { imp::any(msg, Location::caller()) }
    pub fn panicking() -> bool { imp::panicking() }
    #[cfg(panic = "unwind")] pub use imp::{set_hook, take_hook, PanicHookInfo};
    #[cfg(panic = "unwind")] pub(crate) mod imp {
        use super::*;
        use crate::{fmt, mem, process, ptr, slice, str, stdio::_eprint, vec::Vec};
        /// 1: what `raise` sends is caught, at least by the start of the program. 2: a panic aborts, with `-C panic=abort`. Made by the linker. A program that asks has all that is here.
        fn unwinds() -> u32 { 0 }

        // After library/std/src/panicking.rs. There is one thread.
        static mut COUNT: usize = 0; static mut IN_HOOK: bool = false; static mut NOTED: bool = false;
        type Hook = Box<dyn Fn(&PanicHookInfo<'_>) + 'static + Sync + Send>;
        static mut HOOK: Option<Hook> = None;
        /// Gets what nobody has caught, for the tests of a program.
        pub(crate) static mut LAST: Option<fn(&(dyn Any + Send))> = None;
        #[derive(Debug)] pub struct PanicHookInfo<'a> { payload: &'a (dyn Any + Send), location: &'static Location<'static>, can_unwind: bool, force_no_backtrace: bool }
        impl<'a> PanicHookInfo<'a> {
            #[must_use] pub fn payload(&self) -> &(dyn Any + Send) { self.payload }
            #[must_use] pub fn payload_as_str(&self) -> Option<&str> { as_str(self.payload) }
            #[must_use] pub fn location(&self) -> Option<&'static Location<'static>> { Some(self.location) }
            #[must_use] pub fn can_unwind(&self) -> bool { self.can_unwind }
        }
        impl fmt::Display for PanicHookInfo<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("panicked at ")?; self.location.fmt(f)?;
                if let Some(p) = self.payload_as_str() { f.write_str(":\n")?; f.write_str(p)?; }
                Ok(())
            }
        }
        pub fn panicking() -> bool { unsafe { COUNT != 0 } }
        fn default_hook(i: &PanicHookInfo<'_>) {
            let first = unsafe { !i.force_no_backtrace && !mem::replace(&mut *&raw mut NOTED, true) };
            _eprint(format_args!("\nthread 'main' panicked at {}:\n{}\n{}", i.location, as_str(i.payload).unwrap_or("Box<dyn Any>"), if first { "note: run with `RUST_BACKTRACE=1` environment variable to display a backtrace\n" } else { "" }));
        }
        pub fn set_hook(hook: Hook) {
            if panicking() { panic!("cannot modify the panic hook from a panicking thread"); }
            unwinds();
            drop(unsafe { mem::replace(&mut *&raw mut HOOK, Some(hook)) });
        }
        pub fn take_hook() -> Hook {
            if panicking() { panic!("cannot modify the panic hook from a panicking thread"); }
            unwinds();
            unsafe { mem::replace(&mut *&raw mut HOOK, None) }.unwrap_or_else(|| Box::new(default_hook))
        }
        trait Payload { fn take(&mut self) -> Box<dyn Any + Send>; fn get(&mut self) -> &(dyn Any + Send); fn text(&mut self) -> &str { "" } }
        impl Payload for &'static str { fn take(&mut self) -> Box<dyn Any + Send> { Box::new(*self) } fn get(&mut self) -> &(dyn Any + Send) { self } fn text(&mut self) -> &str { self } }
        struct Format<'a>(&'a fmt::Arguments<'a>, Option<String>);
        impl Format<'_> { fn fill(&mut self) -> &mut String { let m = self.0; self.1.get_or_insert_with(|| crate::string::format(*m)) } }
        impl Payload for Format<'_> { fn take(&mut self) -> Box<dyn Any + Send> { Box::new(mem::take(self.fill())) } fn get(&mut self) -> &(dyn Any + Send) { self.fill() } }
        struct Own<M>(Option<M>);
        impl<M: Any + Send> Payload for Own<M> {
            fn take(&mut self) -> Box<dyn Any + Send> { match self.0.take() { Some(m) => Box::new(m), None => process::abort() } }
            fn get(&mut self) -> &(dyn Any + Send) { match &self.0 { Some(m) => m, None => process::abort() } }
        }
        pub fn any<M: Any + Send>(m: M, at: &'static Location<'static>) -> ! { panic_with(&mut Own(Some(m)), at, true, false) }
        fn panic_with(p: &mut dyn Payload, location: &'static Location<'static>, can_unwind: bool, force_no_backtrace: bool) -> ! {
            unsafe {
                COUNT += 1;
                if IN_HOOK { _eprint(format_args!("panicked at {location}:\n{}\nthread panicked while processing panic. aborting.\n", p.text())); process::abort(); }
                IN_HOOK = true;
                let i = PanicHookInfo { payload: p.get(), location, can_unwind, force_no_backtrace };
                match &*&raw const HOOK { None => default_hook(&i), Some(h) => h(&i) }
                IN_HOOK = false;
                if !can_unwind { _eprint(format_args!("thread caused non-unwinding panic. aborting.\n")); process::abort(); }
                raise(p.take())
            }
        }
        pub fn resume(payload: Box<dyn Any + Send>) -> ! {
            unsafe { COUNT += 1; if IN_HOOK { _eprint(format_args!("thread panicked while processing panic. aborting.\n")); process::abort(); } }
            raise(payload)
        }
        /// `panic!` with arguments.
        unsafe fn __unwind_begin(m: &fmt::Arguments<'_>, at: &Location<'static>) -> ! {
            let at = Location::of(at.file(), at.line(), at.column());
            if let Some(mut s) = m.as_str() { panic_with(&mut s, at, true, false) }
            panic_with(&mut Format(m, None), at, true, false)
        }
        // What `rt_report` finds of a check that has failed.
        #[repr(C)] #[derive(Clone, Copy)] struct Found { file: *const u8, n: usize, line: u32, col: u32, text: *const u8, len: usize, fixed: usize }
        static mut FOUND: Option<Found> = None; static mut SAID: Vec<u8> = Vec::new();
        unsafe extern "C" fn __unwind_said(f: i32, p: *const u8, n: usize) -> isize {
            unsafe { if f < 0 { FOUND = Some(*(p as *const Found)); } else { (*&raw mut SAID).extend_from_slice(slice::from_raw_parts(p, n)); } }
            n as isize
        }
        /// Begins as `_Unwind_Exception` does.
        #[repr(C, align(16))] pub struct Exception { class: u64, cleanup: Option<unsafe extern "C" fn(i32, *mut Exception)>, private: [u64; 2], own: *const u8, payload: Box<dyn Any + Send> }
        const CLASS: u64 = u64::from_ne_bytes(*b"MOZ\0RUST");
        static OWN: u8 = 0;
        #[cfg(not(target_os = "macos"))] use loaded::*;
        #[cfg(target_os = "macos")] unsafe extern "C" {
            fn _Unwind_RaiseException(e: *mut Exception) -> i32; fn _Unwind_DeleteException(e: *mut Exception);
            fn _Unwind_GetLanguageSpecificData(c: *mut u8) -> *const u8; fn _Unwind_GetRegionStart(c: *mut u8) -> usize;
            fn _Unwind_GetIP(c: *mut u8) -> usize; fn _Unwind_GetCFA(c: *mut u8) -> usize; fn _Unwind_GetGR(c: *mut u8, r: i32) -> usize;
            fn _Unwind_SetGR(c: *mut u8, r: i32, v: usize); fn _Unwind_SetIP(c: *mut u8, v: usize);
        }
        /// Elsewhere these are not in libc: the first panic opens the library that has them, so that no other program needs it.
        #[cfg(not(target_os = "macos"))] mod loaded {
            use super::{fatal, mem, Exception};
            const NAMES: [&str; 9] = ["_Unwind_RaiseException\0", "_Unwind_DeleteException\0", "_Unwind_GetLanguageSpecificData\0", "_Unwind_GetRegionStart\0", "_Unwind_GetIP\0", "_Unwind_GetCFA\0", "_Unwind_GetGR\0", "_Unwind_SetGR\0", "_Unwind_SetIP\0"];
            static mut AT: [usize; 9] = [0; 9];
            // In glibc since 2.34, before that in libdl, where a panic would need one more library; until then there were the others. What is missing is 0: that is what `@` says.
            #[cfg(target_os = "linux")] unsafe extern "C" { #[link_name = "dlopen@"] static OPEN: u8; #[link_name = "dlsym@"] static SYM: u8; #[link_name = "__libc_dlopen_mode@"] static OPEN1: u8; #[link_name = "__libc_dlsym@"] static SYM1: u8; }
            #[cfg(not(target_os = "linux"))] unsafe extern "C" { #[link_name = "dlopen"] static OPEN: u8; #[link_name = "dlsym"] static SYM: u8; }
            fn load() {
                unsafe {
                    #[cfg(target_os = "linux")] let (open, sym, mode) = if &raw const OPEN as usize != 0 { (&raw const OPEN as usize, &raw const SYM as usize, 2) } else { (&raw const OPEN1 as usize, &raw const SYM1 as usize, 2 | i32::MIN) };
                    #[cfg(not(target_os = "linux"))] let (open, sym, mode) = (&raw const OPEN as usize, &raw const SYM as usize, 2);
                    if open == 0 { fatal("no `dlopen` to unwind with"); }
                    let l = mem::transmute::<usize, unsafe extern "C" fn(*const u8, i32) -> *mut u8>(open)("libgcc_s.so.1\0".as_ptr(), mode);
                    if l.is_null() { fatal("cannot open libgcc_s.so.1 to unwind"); }
                    for i in 0..9 { AT[i] = mem::transmute::<usize, unsafe extern "C" fn(*mut u8, *const u8) -> usize>(sym)(l, NAMES[i].as_ptr()); if AT[i] == 0 { fatal("libgcc_s.so.1 lacks something to unwind with"); } }
                }
            }
            fn at(i: usize) -> usize { unsafe { if AT[8] == 0 { load(); } AT[i] } }
            pub unsafe fn _Unwind_RaiseException(e: *mut Exception) -> i32 { unsafe { mem::transmute::<usize, unsafe extern "C-unwind" fn(*mut Exception) -> i32>(at(0))(e) } }
            pub unsafe fn _Unwind_DeleteException(e: *mut Exception) { unsafe { mem::transmute::<usize, unsafe extern "C" fn(*mut Exception)>(at(1))(e) } }
            pub unsafe fn _Unwind_GetLanguageSpecificData(c: *mut u8) -> *const u8 { unsafe { mem::transmute::<usize, unsafe extern "C" fn(*mut u8) -> *const u8>(at(2))(c) } }
            unsafe fn get(i: usize, c: *mut u8) -> usize { unsafe { mem::transmute::<usize, unsafe extern "C" fn(*mut u8) -> usize>(at(i))(c) } }
            pub unsafe fn _Unwind_GetRegionStart(c: *mut u8) -> usize { unsafe { get(3, c) } }
            pub unsafe fn _Unwind_GetIP(c: *mut u8) -> usize { unsafe { get(4, c) } }
            pub unsafe fn _Unwind_GetCFA(c: *mut u8) -> usize { unsafe { get(5, c) } }
            /// The tables number rbp 6; in the instructions, and in our rows, it is 5.
            pub unsafe fn _Unwind_GetGR(c: *mut u8, r: i32) -> usize { unsafe { mem::transmute::<usize, unsafe extern "C" fn(*mut u8, i32) -> usize>(at(6))(c, if r == 5 { 6 } else { r }) } }
            pub unsafe fn _Unwind_SetGR(c: *mut u8, r: i32, v: usize) { unsafe { mem::transmute::<usize, unsafe extern "C" fn(*mut u8, i32, usize)>(at(7))(c, r, v) } }
            pub unsafe fn _Unwind_SetIP(c: *mut u8, v: usize) { unsafe { mem::transmute::<usize, unsafe extern "C" fn(*mut u8, usize)>(at(8))(c, v) } }
        }
        pub(crate) fn fatal(m: &str) -> ! { crate::stdio::_eprint(format_args!("fatal runtime error: {m}, aborting\n")); crate::process::abort() }
        fn raise(payload: Box<dyn Any + Send>) -> ! {
            match unwinds() { 0 => { if let Some(f) = unsafe { LAST } { f(&*payload); } process::exit(101) } 2 => process::abort(), _ => {} }
            unsafe {
                let r = _Unwind_RaiseException(Box::into_raw(Box::new(Exception { class: CLASS, cleanup: Some(deleted), private: [0; 2], own: &OWN, payload })));
                crate::stdio::_eprint(format_args!("fatal runtime error: failed to initiate panic, error {r}, aborting\n"));
                crate::process::abort()
            }
        }
        /// Somebody else has caught a panic of ours and drops it.
        unsafe extern "C" fn deleted(_: i32, e: *mut Exception) { unsafe { drop(Box::from_raw(e)); } fatal("Rust panics must be rethrown") }
        pub(super) unsafe fn payload(e: *mut u8) -> Box<dyn Any + Send> {
            unsafe {
                let e = e as *mut Exception;
                if (*e).class != CLASS { _Unwind_DeleteException(e); fatal("Rust cannot catch foreign exceptions"); }
                if (*e).own != &raw const OWN { fatal("Rust panics must be rethrown"); }
                COUNT -= 1;
                Box::from_raw(e).payload
            }
        }
        /// What the code of a check that failed goes on with, when its message is written.
        fn __unwind_start() -> ! {
            unsafe {
                // Without messages in the program there is nothing to say.
                let Some(f) = mem::replace(&mut *&raw mut FOUND, None) else { resume(Box::new("explicit panic")) };
                let said = String::from_utf8_unchecked(mem::take(&mut *&raw mut SAID));
                let at = Location::of(str::from_utf8_unchecked(slice::from_raw_parts(f.file, f.n)), f.line, f.col);
                if f.fixed == 0 { panic_with(&mut Own(Some(said)), at, true, false) }
                let catch = f.fixed & 2 == 0;
                panic_with(&mut if f.text.is_null() { &*String::leak(said) } else { str::from_utf8_unchecked(slice::from_raw_parts(f.text, f.len)) }, at, catch, false)
            }
        }
        /// Nobody but the start of the program has caught it.
        unsafe fn __unwind_main(e: *mut u8) { unsafe { let p = payload(e); if let Some(f) = LAST { f(&*p); } drop(p); } }
        fn stuck(c: bool) -> ! {
            let (mut m, l) = if c { ("panic in a function that cannot unwind", 225) } else { ("panic in a destructor during cleanup", 233) };
            panic_with(&mut m, Location::of("library/core/src/panicking.rs", l, 5), false, !c)
        }
        /// Runs one drop on the way up. Another panic may not get out of that: it says so.
        extern "C" fn __unwind_drop(f: unsafe fn(*mut u8), p: *mut u8) { unsafe { f(p); } }
        // What core/src/unwind.rs writes.
        unsafe fn var(p: &mut *const u8) -> usize { let (mut v, mut sh) = (0, 0); loop { let b = unsafe { **p }; *p = p.wrapping_add(1); v |= (b as usize & 127) << sh; if b < 128 { return v; } sh += 7; } }
        unsafe fn sig(p: &mut *const u8) -> usize { let v = unsafe { var(p) }; v >> 1 ^ 0usize.wrapping_sub(v & 1) }
        unsafe fn byte(p: &mut *const u8) -> usize { let b = unsafe { **p }; *p = p.wrapping_add(1); b as usize }
        /// An address; if not `on`, only gets behind it.
        unsafe fn spot(p: &mut *const u8, c: *mut u8, on: bool) -> usize {
            unsafe {
                let r = byte(p); let n = byte(p);
                let mut a = if r == 0 { _Unwind_GetCFA(c) } else { _Unwind_GetGR(c, r as i32 - 1) }.wrapping_add(sig(p));
                for _ in 1..n { let o = sig(p); if on { a = (*(a as *const usize)).wrapping_add(o); } }
                a
            }
        }
        unsafe fn glue(p: &mut *const u8) -> unsafe fn(*mut u8) { unsafe { let d = (*p as *const i32).read_unaligned() as isize as usize; crate::mem::transmute((*p as usize).wrapping_add(d)) } }
        /// Does all that is due in frame `c`, whose rows are at `p`.
        unsafe fn run(mut p: *const u8, c: *mut u8) {
            unsafe {
                let pc = _Unwind_GetIP(c) - 1 - _Unwind_GetRegionStart(c);
                let (mut at, mut step) = (0, 0);
                for _ in 0..var(&mut p) { at += var(&mut p); let s = var(&mut p); if at <= pc { step = s; } }
                let steps = p;
                while step != 0 {
                    let mut p = steps.add(step - 1);
                    let k = byte(&mut p);
                    step = var(&mut p);
                    let mut on = k & 4 == 0 || *((_Unwind_GetCFA(c) + var(&mut p)) as *const u8) != 0;
                    for _ in 0..k >> 3 {
                        let a = spot(&mut p, c, on);
                        let k = byte(&mut p); let v = sig(&mut p); let n = var(&mut p);
                        let sh = 64 - (8 << (k & 3));
                        if on { let x = match k & 3 { 0 => *(a as *const u8) as usize, 1 => *(a as *const u16) as usize, 2 => *(a as *const u32) as usize, _ => *(a as *const usize) }; on = (x.wrapping_sub(v) << sh >> sh < n) == (k & 128 == 0); }
                    }
                    let a = spot(&mut p, c, on);
                    if !on { continue; }
                    match k & 3 {
                        0 => __unwind_drop(glue(&mut p), a as *mut u8),
                        3 => { let to = spot(&mut p, c, true) as *mut u8; let n = var(&mut p); if n == 0 { *to = 2; } else { crate::ptr::copy(a as *const u8, to, n); } }
                        k => {
                            let left = spot(&mut p, c, true); let z = var(&mut p);
                            let (first, n) = if k == 1 { (1, left) } else { let n = var(&mut p); (0usize.wrapping_sub(n - left), 0) };
                            let f = glue(&mut p);
                            let mut i = first; while i != n { __unwind_drop(f, a.wrapping_add(i.wrapping_mul(z)) as *mut u8); i = i.wrapping_add(1); }
                        }
                    }
                }
            }
        }
        /// Called by the unwinder for each frame with rows: first to find who catches (`actions` & 1), then again on the way there. Forced unwinding (8) only drops.
        unsafe extern "C" fn __unwind_personality(_version: i32, actions: i32, _class: u64, e: *mut Exception, c: *mut u8) -> i32 {
            const FOUND: i32 = 6; const LAND: i32 = 7; const GO_ON: i32 = 8;
            unsafe {
                let mut rows = _Unwind_GetLanguageSpecificData(c);
                if rows.is_null() { return GO_ON; }
                let kind = byte(&mut rows);
                if actions & 1 != 0 { return if kind == 0 { GO_ON } else { FOUND }; }
                if kind != 1 { run(rows, c); }
                if kind == 0 || actions & 8 != 0 { return GO_ON; }
                if kind != 1 { stuck(kind == 2); }
                let pad = var(&mut rows);
                _Unwind_SetGR(c, 0, e as usize);
                _Unwind_SetIP(c, _Unwind_GetRegionStart(c) + pad);
                LAND
            }
        }
    }
    #[cfg(not(panic = "unwind"))] mod imp {
        use super::*;
        pub fn resume(_: Box<dyn Any + Send>) -> ! { panic!() }
        #[track_caller] pub fn any<M: Any + Send>(m: M, _: &'static Location<'static>) -> ! { panic!("{}", as_str(&m).unwrap_or("Box<dyn Any>")) }
        pub fn panicking() -> bool { false }
        pub unsafe fn payload(_: *mut u8) -> Box<dyn Any + Send> { panic!() }
    }
}
