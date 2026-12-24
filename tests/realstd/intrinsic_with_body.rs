#![feature(intrinsics, core_intrinsics)] #![allow(internal_features)]
// A body for an intrinsic that the compiler knows is not used.
#[rustc_intrinsic] pub unsafe fn vtable_size(_p: *const ()) -> usize { panic!() }
trait T {} impl T for [u16; 5] {}
fn main() { let x: &dyn T = &[0u16; 5]; let (_, v): (*const (), *const ()) = unsafe { std::mem::transmute(x) }; println!("{}", unsafe { vtable_size(v) }); }
