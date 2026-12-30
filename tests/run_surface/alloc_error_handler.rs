// edition: 2021
// flags: -Cpanic=abort
// Without std: `#[alloc_error_handler]`.
#![no_std] #![no_main] #![feature(alloc_error_handler)]
extern crate alloc; use core::alloc::{GlobalAlloc, Layout};
#[link(name = "c")] unsafe extern "C" { fn exit(n: i32) -> !; fn puts(s: *const u8) -> i32; }
struct No; unsafe impl GlobalAlloc for No { unsafe fn alloc(&self, _: Layout) -> *mut u8 { core::ptr::null_mut() } unsafe fn dealloc(&self, _: *mut u8, _: Layout) {} }
#[global_allocator] static A: No = No;
#[alloc_error_handler] fn oom(l: Layout) -> ! { unsafe { puts(c"none left".as_ptr() as _); exit(l.size() as i32 + l.align() as i32) } }
#[panic_handler] fn p(_: &core::panic::PanicInfo) -> ! { unsafe { puts(c"panic".as_ptr() as _); exit(1) } }
#[unsafe(no_mangle)] extern "C" fn main() -> i32 { let b = alloc::boxed::Box::new([1u32; 5]); b[0] as i32 }
#[unsafe(no_mangle)] extern "C" fn rust_eh_personality() {}
