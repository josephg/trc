// rustc: error: no rules expected reserved identifier `_`
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
struct D(i64); impl Drop for D { fn drop(&mut self) { say(self.0); } } macro_rules! two { ($a:expr, $b:expr, $v:expr) => { ($a, $b) = $v }; } fn main() { let mut a = D(1); let mut b = D(2); two!(a, b, (D(3), D(4))); say(100); two!(a, _, (D(5), D(6))); say(101); }
