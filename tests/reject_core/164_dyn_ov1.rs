// E0119
fn num(n: usize) { let _ = n; }
trait A {} trait B {} impl<T: ?Sized + A> B for T {} impl B for dyn A {} fn main() {}
