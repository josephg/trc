use std::sync::atomic::{AtomicU8, Ordering};
#[allow(invalid_atomic_ordering)]
fn f() { AtomicU8::new(1).load(Ordering::Release); }
fn main() {
    f();
    AtomicU8::new(1).load(Ordering::Release); //~ ERROR
}
