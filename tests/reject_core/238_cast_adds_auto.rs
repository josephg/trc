// E0804
fn num(n: usize) { let _ = n; }
trait A {} fn f(a: *const dyn A) -> *const (dyn A + Send) { a as _ } fn main() { }
