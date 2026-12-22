// No line feed at the end of files; the last token of one and the first of the next must not grow together.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a;
mod b;
mod c;
mod d;
mod e;
fn main() { p(a::X); p(b::x1::n()); p(c::n()); p(d::n()); p(e::n()) }