// How a panic gets up the stack, after library/panic_unwind/src/gcc.rs and library/std/src/panicking.rs of Rust (Copyright (c) The Rust Project Contributors, MIT or
// Apache-2.0). The linker makes `attempt`, and the code around `main`, which calls `__unwind_main`. Design: docs/design/unwind.md. Fns with `__` in front are known to the compiler.
pub mod unwind_ {
    use crate::{any::Any, boxed::Box, mem::ManuallyDrop, panic::UnwindSafe};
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
    pub fn resume_unwind(payload: Box<dyn Any + Send>) -> ! { imp::raise(payload) }
    // Elsewhere `_Unwind_*` are not in libc: they will come by `dlopen`.
    #[cfg(target_os = "macos")] mod imp {
        use super::*;
        /// Begins as `_Unwind_Exception` does.
        #[repr(C, align(16))] pub struct Exception { class: u64, cleanup: Option<unsafe extern "C" fn(i32, *mut Exception)>, private: [u64; 2], own: *const u8, payload: Box<dyn Any + Send> }
        const CLASS: u64 = u64::from_ne_bytes(*b"MOZ\0RUST");
        static OWN: u8 = 0;
        unsafe extern "C" {
            fn _Unwind_RaiseException(e: *mut Exception) -> i32; fn _Unwind_DeleteException(e: *mut Exception);
            fn _Unwind_GetLanguageSpecificData(c: *mut u8) -> *const u8; fn _Unwind_GetRegionStart(c: *mut u8) -> usize;
            fn _Unwind_GetIP(c: *mut u8) -> usize; fn _Unwind_GetCFA(c: *mut u8) -> usize; fn _Unwind_GetGR(c: *mut u8, r: i32) -> usize;
            fn _Unwind_SetGR(c: *mut u8, r: i32, v: usize); fn _Unwind_SetIP(c: *mut u8, v: usize);
        }
        fn fatal(m: &str) -> ! { crate::stdio::_eprint(format_args!("fatal runtime error: {m}, aborting\n")); crate::process::abort() }
        pub(super) fn raise(payload: Box<dyn Any + Send>) -> ! {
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
                Box::from_raw(e).payload
            }
        }
        /// What the code of a check that failed goes on with, when its message is written.
        fn __unwind_start() -> ! { raise(Box::new("panic")) }
        /// Nobody but the start of the program has caught it.
        unsafe fn __unwind_main(e: *mut u8) { unsafe { drop(payload(e)); } }
        fn stuck(c: bool) -> ! { let (m, l) = if c { ("panic in a function that cannot unwind", 225) } else { ("panic in a destructor during cleanup", 233) }; crate::stdio::_eprint(format_args!("\nthread 'main' panicked at library/core/src/panicking.rs:{l}:5:\n{m}\nthread caused non-unwinding panic. aborting.\n")); crate::process::abort() }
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
                        3 => { let to = spot(&mut p, c, true); crate::ptr::copy(a as *const u8, to as *mut u8, var(&mut p)); }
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
    #[cfg(not(target_os = "macos"))] mod imp {
        use super::*;
        pub(super) fn raise(_: Box<dyn Any + Send>) -> ! { panic!() }
        pub(super) unsafe fn payload(_: *mut u8) -> Box<dyn Any + Send> { panic!() }
    }
}
