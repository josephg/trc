// E0220
fn num(n: usize) { let _ = n; }
trait A { fn f(&self); } fn main() { let x: &dyn A<T = u8>; }
