// E0038
fn num(n: usize) { let _ = n; }
trait A { const N: usize; } fn g(a: &dyn A) {} fn main() {}
