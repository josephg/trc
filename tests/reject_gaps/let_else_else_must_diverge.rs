// rustc: error[E0308]: `else` clause of `let...else` does not diverge
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
enum Option<T> { None, Some(T) } use Option::*; fn f(o: Option<i64>) -> i64 { let Some(x) = o else { say(1); }; x } fn main() { f(None); }
