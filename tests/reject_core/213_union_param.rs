// E0277
fn num(n: usize) { let _ = n; }
use std::mem::ManuallyDrop; union U<T: ?Sized> { v: ManuallyDrop<T> } fn main() {}
