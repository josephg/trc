use std::sync::atomic::{self, AtomicBool, AtomicPtr, AtomicU8, Ordering};
static X: AtomicU8 = AtomicU8::new(1);
fn main() { atomic::fence(Ordering::Relaxed); }
