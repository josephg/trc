// E0119
fn num(n: usize) { let _ = n; }
trait A {} trait B {} impl B for dyn A {} impl B for dyn A {} fn main() {}
