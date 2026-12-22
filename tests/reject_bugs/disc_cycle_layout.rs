extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
enum B { X = core::mem::size_of::<B>() as isize, Y = 9 } fn main() { p(B::X as isize); }
