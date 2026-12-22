// E0606
fn num(n: usize) { let _ = n; }
trait T<X> {} impl T<u8> for u8 {} fn main() { let a: *const dyn T<u8> = &1u8; let b = a as *const dyn T<u16>; }
