#![feature(core_intrinsics)]
#![allow(internal_features)]
use std::intrinsics::{self, AtomicOrdering};
fn main() { let mut b = true; let p = &raw mut b; unsafe { intrinsics::atomic_store::<bool, { AtomicOrdering::SeqCst }, false>(p, false); } }
