// `#[path]` on an inline module inside x.rs, x/mod.rs and a file that itself came through `#[path]`.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod x;
mod y;
#[path = "z/zz.rs"] mod z;
fn main() { p(x::i::a::n()); p(y::i::a::n()); p(z::i::a::n()); }
