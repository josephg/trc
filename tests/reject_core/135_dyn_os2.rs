// E0038
fn num(n: usize) { let _ = n; }
trait A { fn f(&self) -> Self; } fn g(a: &dyn A) {} fn main() {}
