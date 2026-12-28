// An intrinsic that generic code calls for a type that it is not for was an illegal instruction. One error for each file: a project ends with the first.
#![feature(core_intrinsics)]
#![allow(internal_features)]
use std::intrinsics::{atomic_load, AtomicOrdering::SeqCst};
#[derive(Clone, Copy)] struct S(u8, u8, u8);
fn load<T: Copy>(p: &T) -> T { unsafe { atomic_load::<T, { SeqCst }, false>(p) } } //~ ERROR
fn main() { load(&S(1, 2, 3)); load(&7); load(&7i128); }
