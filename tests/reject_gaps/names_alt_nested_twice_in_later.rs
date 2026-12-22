// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn main() { match ((2i64, 3i64), 1i64) { ((x, 2), 5) | ((2, x) | (x, 7), x) => say(x), _ => {} } }
