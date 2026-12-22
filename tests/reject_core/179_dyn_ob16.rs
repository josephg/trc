// E0746
fn num(n: usize) { let _ = n; }
trait A {} fn f() -> dyn A {} fn main() { }
