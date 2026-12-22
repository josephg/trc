// rustc: error[E0308]: mismatched types
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn g(n: i64) -> bool { say(n); false } fn main() { match (1i64, 2i64, 3i64, 4i64) { (a, b, c, d) if g(0) => {} (( (x, _) | (_, x)), _) if false => {} _ => {} } }
