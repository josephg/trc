// E0277
fn num(n: usize) { let _ = n; }
fn main() { let a: *const [u8] = &[1u8]; let b = a as *const dyn Send; }
