// E0119
fn num(n: usize) { let _ = n; }
trait B {} impl<T: ?Sized> B for &T {} impl B for &str {} fn main() {}
