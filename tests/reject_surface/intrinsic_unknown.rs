#![feature(intrinsics)]
#[rustc_intrinsic] fn no_such(x: i32) -> i32; //~ ERROR
fn main() { no_such(1); }
