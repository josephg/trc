// error: expected basic integer or pointer type, found `bool`
#![feature(core_intrinsics)] #![allow(internal_features)] use std::intrinsics::{self, AtomicOrdering::*}; fn main() { unsafe { println!("{}", intrinsics::atomic_load::<_, { SeqCst }, false>(&true)); } }
