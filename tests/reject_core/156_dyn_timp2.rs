// E0371
fn num(n: usize) { let _ = n; }
trait A { fn f(&self) -> usize; } impl A for dyn A { fn f(&self) -> usize { 1 } } fn main() {}
