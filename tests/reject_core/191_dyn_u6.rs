// E0308
fn num(n: usize) { let _ = n; }
trait A { type T; } trait B: A {} impl A for u8 { type T = usize; } impl B for u8 {} fn main() { let x: &dyn B<T = usize> = &1u8; let y: &dyn A<T = u8> = x; }
