// E0038
fn num(n: usize) { let _ = n; }
trait A { fn f(&self, x: impl Copy); } fn g(a: &dyn A) {} fn main() {}
