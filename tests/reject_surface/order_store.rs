use std::sync::atomic::{self, AtomicBool, AtomicPtr, AtomicU8, Ordering};
static X: AtomicU8 = AtomicU8::new(1);
fn main() { AtomicBool::new(true).store(false, atomic::Ordering::Acquire); }
