// An intrinsic that generic code calls for a type that it is not for was an illegal instruction. One error for each file: a project ends with the first.
#![feature(core_intrinsics)]
#![allow(internal_features)]
fn sum<T: Copy>(x: T) -> T { std::intrinsics::saturating_add(x, x) } //~ ERROR
fn main() { sum(true); sum(1); }
