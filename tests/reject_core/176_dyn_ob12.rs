// E0277
fn num(n: usize) { let _ = n; }
trait A {} struct S { a: dyn A, b: u8 } fn main() {}
