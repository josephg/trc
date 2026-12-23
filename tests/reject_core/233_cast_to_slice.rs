// E0606
fn num(n: usize) { let _ = n; }
fn main() { let a: *const dyn Send = &1u8; let b = a as *const [u8]; }
