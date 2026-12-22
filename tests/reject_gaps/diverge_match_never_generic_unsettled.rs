// rustc: error[E0282]: type annotations needed
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
enum O<T> { N, S(T) } fn f() -> u8 { match ({ return 3; }) { O::S(x) => 1, O::N => 4 } } fn main() { say(f() as i64); }
