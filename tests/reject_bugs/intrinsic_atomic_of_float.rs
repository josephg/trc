// An intrinsic that generic code calls for a type that it is not for was an illegal instruction. One error for each file: a project ends with the first.
#![feature(core_intrinsics)]
#![allow(internal_features)]
use std::intrinsics::{atomic_xchg, AtomicOrdering::SeqCst};
fn swap<T: Copy>(p: &mut T, x: T) -> T { unsafe { atomic_xchg::<T, { SeqCst }>(p, x) } } //~ ERROR
fn main() { swap(&mut 1.5, 2.5); swap(&mut 1, 2); }
