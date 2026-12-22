// E0191
fn num(n: usize) { let _ = n; }
trait A { type T; } trait B: A {} fn g(a: &dyn B) {} fn main() {}
