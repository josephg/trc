use std::sync::atomic::AtomicU8;
struct S { a: &'static AtomicU8 }
static B: S = S { a: &AtomicU8::new(1) };
fn main() { let _ = B.a; }
