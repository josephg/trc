// E0277
fn num(n: usize) { let _ = n; }
trait A {} impl A for str {} fn main() { let x: &dyn A = "abc"; }
