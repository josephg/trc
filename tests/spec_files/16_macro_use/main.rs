// `#[macro_use]` on `mod x;`: the macros go on behind it, also through two files; without it they do not.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[macro_use]
mod a;
macro_rules! first { () => { a1!() } }
#[macro_use] mod b;
mod quiet;
mod user;
fn main() { p(a1!()); p(a2!()); p(b1!()); p(first!()); p(user::n()); p(quiet::n()); }
