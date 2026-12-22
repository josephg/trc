// E0038
fn num(n: usize) { let _ = n; }
trait A { type T<U>; } fn g(a: &dyn A) {} fn main() {}
