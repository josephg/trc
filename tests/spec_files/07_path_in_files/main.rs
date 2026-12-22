// `#[path]` in x.rs and in x/mod.rs is relative to the directory that holds the file: not to `x/` for x.rs.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod x;
mod y;
fn main() { p(x::a::n()); p(x::b::n()); p(y::a::n()); p(y::b::n()); }
