// E0225
fn num(n: usize) { let _ = n; }
trait A {} trait B {} fn main() { let x: &(dyn A + B); }
