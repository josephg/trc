extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
const H: i32 = { let mut x = 1; let a = x + { x = 5; x }; let mut i = 0; let mut s = 0; while i < 3 { s = s + i * { i = i + 1; i }; let r = &mut i; *r = *r + 0; } a * 100 + s };
struct G<T>(T); impl<T> G<T> { const H: usize = { let mut x = core::mem::size_of::<T>(); let r = &mut x; *r = *r + 1; x + { x = 50; x } }; }
fn main() { p(H as isize); p(G::<u16>::H as isize); }
