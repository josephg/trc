// E0133
fn num(n: usize) { let _ = n; }
trait A { unsafe fn f(&self) -> usize; } impl A for u8 { unsafe fn f(&self) -> usize { 5 } } fn main() { let x: &dyn A = &1u8; num(x.f()); }
