// An alignment of 0 is taken as 1.
#![feature(core_intrinsics, const_heap)]
#![allow(internal_features)]
use std::intrinsics::{const_allocate, const_deallocate};
const N: usize = unsafe {
    let p = const_allocate(0, 0);
    const_deallocate(p, 0, 0);
    7
};
fn main() { println!("{N}"); }
