// Macros defined before `mod x;` are known in x.rs and below, in the version of that moment; those of x.rs end with it.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
macro_rules! v { () => { 1 } }
mod a;
macro_rules! v { () => { 2 } }
mod b;
mod c;
fn main() { p(a::n()); p(a::d::n()); p(b::n()); p(c::n()); p(v!()); }
