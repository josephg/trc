// rustc: error: function parameters require top-level or-patterns in parentheses
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn f((x, 1) | (x, _): (i64, i64)) -> i64 { x } fn main() { say(f((3, 4))); }
