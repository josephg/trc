// E0038
fn num(n: usize) { let _ = n; }
trait X { type A<'a> where Self: 'a; } fn f(x: &dyn X) {} fn main() {}
