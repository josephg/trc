// E0038
fn num(n: usize) { let _ = n; }
trait A { async fn f(&self); } fn g(a: &dyn A) {} fn main() {}
