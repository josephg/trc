// An intrinsic that generic code calls for a type that it is not for was an illegal instruction. One error for each file: a project ends with the first.
#![feature(core_intrinsics)]
#![allow(internal_features)]
fn sum<T: Copy>(x: T) -> T { std::intrinsics::fadd_algebraic(x, x) } //~ ERROR
fn main() { sum(1); }
