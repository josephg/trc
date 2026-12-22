// A file loaded through `#[path]` looks for its children in its own directory, whatever it is called.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[path = "sub/a.rs"] mod x;
#[path = "sub/b/mod.rs"] mod y;
#[path = "flat.rs"] mod z;
fn main() { p(x::n()); p(y::n()); p(z::n()); }
