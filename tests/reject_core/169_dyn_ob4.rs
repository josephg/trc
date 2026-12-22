// E0271
fn num(n: usize) { let _ = n; }
trait A { type T; } impl A for u8 { type T = u8; } fn main() { let x: &dyn A<T = u16> = &1u8; }
