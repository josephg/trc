// E0277
fn num(n: usize) { let _ = n; }
trait A {} fn main() { let x: Option<dyn A>; }
