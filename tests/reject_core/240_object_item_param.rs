// E0277
fn num(n: usize) { let _ = n; }
trait Obj { type U: Copy; } fn io<T: ?Sized + Obj>(_: &T) {} fn f<A>(x: &dyn Obj<U = A>) { io(x) } fn main() {}
