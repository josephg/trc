// Macros made by macros in files, and macros that arrive in a file loaded by a macro.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
macro_rules! modules { ($($n:ident)*) => { $(#[macro_use] mod $n;)* } }
modules!(a b);
mod c;
fn main() { p(made_a!(1)); p(made_b!(1)); p(c::n()); }
