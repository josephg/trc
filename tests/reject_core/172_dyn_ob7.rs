// E0308
fn num(n: usize) { let _ = n; }
trait A {} impl A for u8 {} fn main() { let x: &dyn A = &1u8; let y: &(dyn A + Send) = x; }
