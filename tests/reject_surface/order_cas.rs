use std::sync::atomic::{self, AtomicBool, AtomicPtr, AtomicU8, Ordering};
static X: AtomicU8 = AtomicU8::new(1);
use Ordering::*;
fn main() { let _ = X.compare_exchange((1, 2).0, 2, SeqCst, AcqRel); }
