// rustc: error[E0308]: mismatched types
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
struct S { x: u8, y: u16 } fn f() -> S { S { x: return S { x: 1, y: 2 }, y: 5u8 } } fn main() { say(f().y as i64); }
