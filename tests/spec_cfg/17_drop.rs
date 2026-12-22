// Fields and locals that are off are not dropped and do not change the order.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
struct D(i64); impl Drop for D { fn drop(&mut self) { p(self.0); } }
struct S { a: D, #[cfg(off)] b: D, c: D, #[cfg(not(off))] d: D }
fn main() { let _x = D(1); #[cfg(off)] let _y = D(2); let _s = S { a: D(3), c: D(4), d: D(5) }; #[cfg(all())] let _z = D(6); #[cfg(off)] drop(_x); }
