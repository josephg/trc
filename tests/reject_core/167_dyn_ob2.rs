// E0277
fn num(n: usize) { let _ = n; }
trait A {} impl A for *const u8 {} fn main() { let x: &(dyn A + Send) = &(0 as *const u8); }
