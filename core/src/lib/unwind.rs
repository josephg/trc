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
            fn _Unwind_SetGR(c: *mut u8, r: i32, v: usize); fn _Unwind_SetIP(c: *mut u8, v: usize);
        }
        fn fatal(m: &str) -> ! { crate::stdio::_eprint(format_args!("fatal runtime error: {m}, aborting\n")); crate::process::abort() }
        pub fn raise(payload: Box<dyn Any + Send>) -> ! {
            unsafe {
                let r = _Unwind_RaiseException(Box::into_raw(Box::new(Exception { class: CLASS, cleanup: Some(deleted), private: [0; 2], own: &OWN, payload })));
                crate::stdio::_eprint(format_args!("fatal runtime error: failed to initiate panic, error {r}, aborting\n"));
                crate::process::abort()
            }
        }
        /// Somebody else has caught a panic of ours and drops it.
        unsafe extern "C" fn deleted(_: i32, e: *mut Exception) { unsafe { drop(Box::from_raw(e)); } fatal("Rust panics must be rethrown") }
        pub unsafe fn payload(e: *mut u8) -> Box<dyn Any + Send> {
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
        fn stuck(m: &str) -> ! { crate::stdio::_eprint(format_args!("\nthread 'main' panicked at library/core/src/panicking.rs:225:5:\n{m}\nthread caused non-unwinding panic. aborting.\n")); crate::process::abort() }
        /// Called by the unwinder for each frame with rows: first to find who catches (`actions` & 1), then again on the way there. Forced unwinding (8) is none of ours.
        unsafe extern "C" fn __unwind_personality(_version: i32, actions: i32, _class: u64, e: *mut Exception, c: *mut u8) -> i32 {
            const FOUND: i32 = 6; const LAND: i32 = 7; const GO_ON: i32 = 8;
            unsafe {
                let mut rows = _Unwind_GetLanguageSpecificData(c);
                if rows.is_null() || actions & 8 != 0 { return GO_ON; }
                let kind = *rows;
                if actions & 1 != 0 { return if kind == 0 { GO_ON } else { FOUND }; }
                if kind == 0 { return GO_ON; }
                if kind == 2 { stuck("panic in a function that cannot unwind"); }
                let (mut pad, mut sh) = (0, 0);
                loop { rows = rows.add(1); pad |= (*rows as usize & 127) << sh; if *rows < 128 { break; } sh += 7; }
                _Unwind_SetGR(c, 0, e as usize);
                _Unwind_SetIP(c, _Unwind_GetRegionStart(c) + pad);
                LAND
            }
        }
    }
    #[cfg(not(target_os = "macos"))] mod imp {
        use super::*;
        pub fn raise(_: Box<dyn Any + Send>) -> ! { panic!() }
        pub unsafe fn payload(_: *mut u8) -> Box<dyn Any + Send> { panic!() }
    }
}
