// `intrinsics::abort` ends the program at once: no hook, no message.
#![feature(core_intrinsics)]
#![allow(internal_features)]
#[inline(never)] fn f(n: i32) -> i32 { if n > 2 { core::intrinsics::abort_immediate() } n * 2 }
fn main() { println!("{}", f(2)); f(3); println!("not here"); }
