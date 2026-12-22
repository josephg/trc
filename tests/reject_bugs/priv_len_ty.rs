extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct B([u8; m::N as usize]); mod m { mod n { pub enum H { Y = 3 } } pub(super) type N2 = n::H; const N: N2 = N2::Y; } fn main() {}
