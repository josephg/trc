use std::sync::atomic::{self, AtomicBool, AtomicPtr, AtomicU8, Ordering};
static X: AtomicU8 = AtomicU8::new(1);
fn f<T>(x: &AtomicPtr<T>) { x.load(Ordering::AcqRel); }
fn main() {}
