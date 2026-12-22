// rustc: error[E0034]: multiple applicable items in scope
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
struct P<T>(T); impl P<u8> { fn f(x: u8) -> i64 { 1 } } impl P<u16> { fn f(x: u16) -> i64 { 2 } } fn main() { say(P::f(1u8)); }
