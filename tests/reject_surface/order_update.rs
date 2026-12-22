use std::sync::atomic::{self, AtomicBool, AtomicPtr, AtomicU8, Ordering};
static X: AtomicU8 = AtomicU8::new(1);
fn main() { let _ = X.fetch_update(Ordering::Relaxed, Ordering::Release, |x| Some(x)); }
