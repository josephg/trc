// E0061
fn num(n: usize) { let _ = n; }
trait A { fn f(&self, x: u8); } impl A for u8 { fn f(&self, x: u8) {} } fn main() { let x: &dyn A = &1u8; x.f(); }
