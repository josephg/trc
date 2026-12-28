// An intrinsic that generic code calls for a type that it is not for was an illegal instruction. One error for each file: a project ends with the first.
#![feature(core_intrinsics)]
#![allow(internal_features)]
fn whole<T: Copy>(x: f32) -> T { unsafe { std::intrinsics::float_to_int_unchecked(x) } } //~ ERROR
fn main() { whole::<char>(1.0); whole::<u128>(1.0); }
