// E0371
fn num(n: usize) { let _ = n; }
trait A { fn f(&self) -> usize; } trait B: A {} impl A for dyn B { fn f(&self) -> usize { 1 } } fn main() {}
