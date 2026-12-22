// E0191
fn num(n: usize) { let _ = n; }
trait A { type T; } fn g(a: &dyn A) {} fn main() {}
