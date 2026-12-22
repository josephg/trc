// E0277
fn num(n: usize) { let _ = n; }
use std::mem::ManuallyDrop; union U { v: ManuallyDrop<[u8]> } fn main() {}
