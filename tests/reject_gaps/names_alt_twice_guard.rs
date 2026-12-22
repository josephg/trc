// rustc: error[E0416]: identifier `x` is bound more than once in the same pattern
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
enum E { A(i64), B(i64, i64), C } fn main() { match E::C { E::A(x) | E::B(x, x) if true => say(1), _ => say(0) } }
