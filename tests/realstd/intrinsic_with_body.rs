#![feature(intrinsics, core_intrinsics)] #![allow(internal_features)]
// A body for an intrinsic that the compiler knows is not used.
#[rustc_intrinsic] pub unsafe fn vtable_size(_p: *const ()) -> usize { panic!() }
#[rustc_intrinsic(llvm = "llvm.fshl.i64")] const fn size_of_val(a: i64, b: i64, c: i64) -> i64 { a * b * c }
trait T {} impl T for [u16; 5] {}
fn main() { let x: &dyn T = &[0u16; 5]; let (_, v): (*const (), *const ()) = unsafe { std::mem::transmute(x) }; println!("{} {}", unsafe { vtable_size(v) }, const { size_of_val(2, 3, 4) }); }
