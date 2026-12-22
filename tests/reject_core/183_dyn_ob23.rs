// E0599
fn num(n: usize) { let _ = n; }
trait A { fn f(&self); } impl A for u8 { fn f(&self) {} } fn main() { let x: &dyn A = &1u8; x.g(); }
