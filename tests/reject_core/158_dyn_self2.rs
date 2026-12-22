// E0277
fn num(n: usize) { let _ = n; }
trait A { fn f(&self) -> usize; fn me(&self) -> &dyn A { self } } fn main() { }
