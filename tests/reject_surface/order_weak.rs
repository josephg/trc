use std::sync::atomic::{self, AtomicBool, AtomicPtr, AtomicU8, Ordering};
static X: AtomicU8 = AtomicU8::new(1);
fn main() { let _ = X.compare_exchange_weak(1, [2, 3][0], Ordering::SeqCst, Ordering::Release,); }
