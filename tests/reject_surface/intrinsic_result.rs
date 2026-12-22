#![feature(intrinsics)]
#[rustc_intrinsic] fn size_of<T>(); //~ ERROR
fn main() {}
