// E0277
fn num(n: usize) { let _ = n; }
trait A { type O: ?Sized; } struct S; impl A for S { type O = str; } struct F<T: A>(T::O); fn f(x: &str) { let y: &F<S> = &F(*x); } fn main() { f("a"); }
