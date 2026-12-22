// E0038
fn num(n: usize) { let _ = n; }
trait A { fn f(&self) -> impl Copy; } fn g(a: &dyn A) {} fn main() {}
