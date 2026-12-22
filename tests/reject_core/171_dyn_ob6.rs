// E0308
fn num(n: usize) { let _ = n; }
trait A {} trait B {} impl A for u8 {} fn main() { let x: &dyn A = &1u8; let y: &dyn B = x; }
