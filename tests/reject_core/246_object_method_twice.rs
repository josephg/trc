// E0034
fn num(n: usize) { let _ = n; }
trait T { fn f(&self); } impl dyn T { fn f(&self) {} } fn g(x: &dyn T) { x.f(); } fn main() {}
