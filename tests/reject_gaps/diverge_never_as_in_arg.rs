// rustc: error[E0277]: cannot add `u8` to `!`
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn g(a: u8) {} fn f(a: u8) -> u8 { g((return 3) + a); 5 } fn main() { say(f(1) as i64); }
