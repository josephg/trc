// E0034
fn num(n: usize) { let _ = n; }
trait S { fn f(&self); } trait T: S {} impl dyn T { fn f(&self) {} } fn g(x: &dyn T) { x.f(); } fn main() {}
