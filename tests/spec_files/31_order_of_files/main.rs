// Order of `mod` lines, files and uses do not matter: everything is used before it is declared.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
fn main() { p(z::n()); p(m::n()); p(a::n()); }
mod z;
mod m;
mod a;
