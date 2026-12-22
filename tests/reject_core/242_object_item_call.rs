// E0277
fn num(n: usize) { let _ = n; }
trait Obj { type U: Copy; fn m(&self) -> Self::U; } struct N; fn f(x: &dyn Obj<U = N>) { x.m(); } fn main() { }
