// E0038
fn num(n: usize) { let _ = n; }
trait A { fn f(&self) -> Option<Self> where Self: Sized; fn k(&self, o: &[&Self]) {} } fn g(a: &dyn A) {} fn main() {}
