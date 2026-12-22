// rustc: error[E0415]: identifier `x` is bound more than once in this parameter list
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
macro_rules! f { ($a:ident, $b:ident) => { fn g($a: i64, $b: i64) -> i64 { 1 } }; } f!(x, x); fn main() { say(g(1, 2)); }
