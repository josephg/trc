// E0308
fn num(n: usize) { let _ = n; }
trait A { fn a(&self) -> usize; } trait B: A {} trait C { fn c(&self) -> usize; } impl A for dyn C { fn a(&self) -> usize { 5 } } fn main() {} fn f(x: &dyn C) { let y: &dyn A = x; }
