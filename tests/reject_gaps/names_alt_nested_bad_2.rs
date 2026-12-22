// rustc: error[E0408]: variable `y` is not bound in all patterns
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn main() { match ((2i64, 3i64), 1i64) { ((x, 2) | (2, x), y) | ((x, _), _) => say(y), _ => {} } }
