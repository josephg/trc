// rustc: error[E0308]: mismatched types
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
macro_rules! ret { ($e:expr) => { return $e }; } fn f(c: bool) -> i64 { let x: i64 = if c { ret!(3); () } else { 4 }; x } fn main() { say(f(true)); }
