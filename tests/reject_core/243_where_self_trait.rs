// E0038
fn num(n: usize) { let _ = n; }
trait Trait {} trait X { fn foo(&self) where Self: Trait; } fn f(x: &dyn X) {} fn main() {}
