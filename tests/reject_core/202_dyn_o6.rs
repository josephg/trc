// E0599
fn num(n: usize) { let _ = n; }
use std::pin::Pin; trait A { fn f(self: Pin<&mut Self>) -> usize; } impl A for u8 { fn f(self: Pin<&mut Self>) -> usize { 1 } } fn main() { let mut x = 5u8; x.f(); }
