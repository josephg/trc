// rustc: error[E0282]: type annotations needed
extern "C" { fn putchar(c: i32) -> i32; }
fn ch(c: i32) { unsafe { putchar(c); } }
fn num(n: i64) { if n < 0 { ch(45); num(-n); return; } if n >= 10 { num(n / 10); } ch(48 + (n % 10) as i32); }
fn say(n: i64) { num(n); ch(32); }
fn d<T: Mk>() -> T { T::mk() } trait Mk { fn mk() -> Self; } impl Mk for i8 { fn mk() -> i8 { 4 } } fn main() { let w = 1i8 - d(); say(w as i64); }
