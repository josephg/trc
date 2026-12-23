// E0277
fn num(n: usize) { let _ = n; }
trait Obj { type U: Copy; } struct N; fn io<T: ?Sized + Obj>(_: &T) {} fn f(x: &dyn Obj<U = N>) { io(x) } fn main() {}
