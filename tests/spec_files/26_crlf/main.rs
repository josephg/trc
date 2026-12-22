// CR LF as line ends, in some files. In strings it is one LF.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a;
mod b;
fn main() { p(a::n()); p(b::n()); p(line!() as i64); p(a::S.len() as i64); p(b"
"[0] as i64); }
