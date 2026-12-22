#![feature(intrinsics)]
#[rustc_intrinsic] unsafe fn size_of<T>() -> usize; //~ ERROR
fn main() {}
