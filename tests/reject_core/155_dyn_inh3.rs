// E0599
fn num(n: usize) { let _ = n; }
trait A { fn f(&self) -> usize; } impl dyn A { fn twice(&self) -> usize { 1 } } impl A for u8 { fn f(&self) -> usize { *self as usize } } fn main() { let a: &(dyn A + Send) = &4u8; num(a.twice()); }
