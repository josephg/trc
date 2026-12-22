// `}` in column 0 all over the place: ends of blocks, in comments, in strings.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a;
mod b
{
pub mod c;
pub fn n() -> i64 {
if c::n() > 1 {
2
}
else
{
3
}
}
}
fn main() { p(a::n()); p(b::n()); p(a::i::n()); }
