extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: isize) { if n < 0 { unsafe { putchar(45); } num(-n); return; } if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(n: isize) { num(n); unsafe { putchar(10); } }
struct D(isize); impl Drop for D { fn drop(&mut self) { p(self.0); } }
fn main() { let (a, b); (a, b) = (D(1), D(2)); p(b.0 * 10 + a.0); let (c, (mut d, _)): (D, (isize, u8)); if a.0 == 1 { d = 3; c = D(4); p(c.0); } else { d = 5; } d += 1; p(d); let _: D; let (e, f); let mut n = 0; loop { n += 1; if n == 3 { e = D(7); f = "abc"; break; } } p(f.len() as isize); p(e.0); let (x); x = D(9); }
