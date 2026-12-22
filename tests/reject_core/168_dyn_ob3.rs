// E0277
fn num(n: usize) { let _ = n; }
trait A {} fn f<T: A>(t: &T) {} impl A for u8 {} fn main() { let x: &dyn A = &1u8; f(x); }
