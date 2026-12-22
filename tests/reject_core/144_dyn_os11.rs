// E0277
fn num(n: usize) { let _ = n; }
trait A<T> {} trait B: A<Self> {} fn g(a: &dyn B) {} fn main() {}
