// An intrinsic that generic code calls for a type that it is not for was an illegal instruction. One error for each file: a project ends with the first.
#![feature(core_intrinsics)]
#![allow(internal_features)]
fn ones<T: Copy>(x: T) -> u32 { std::intrinsics::ctpop(x) } //~ ERROR
fn main() { ones(1.5); ones(1u128); }
