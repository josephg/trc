// E0277
fn num(n: usize) { let _ = n; }
trait Su { type U: Copy; } trait Obj: Su {} struct N; fn io<T: ?Sized + Su>(_: &T) {} fn f(x: &dyn Obj<U = N>) { io(x) } fn main() {}
