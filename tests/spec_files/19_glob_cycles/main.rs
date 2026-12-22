// Files that import each other with globs, in circles.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a;
mod b;
mod c;
use a::*;
fn main() { p(fa()); p(fb()); p(fc()); p(b::fa()); p(c::sum()); p(X + b::X); }
