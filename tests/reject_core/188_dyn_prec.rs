// ambiguous `+` in a type
fn num(n: usize) { let _ = n; }
trait A {} fn f(x: &dyn A + Send) {} fn main() {}
