// E0038
fn num(n: usize) { let _ = n; }
trait A: Sized { } fn g(a: &dyn A) {} fn main() {}
