// `#[path]` in the root: relative to the directory of the file; any name and extension will do.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[path = "other.rs"] mod a;
#[path = "sub/deep/c.rs"] mod b;
#[path = "./sub/../sub/d.txt"] pub mod c;
#[path = "noextension"]
mod d;
#[path = "with space.rs"] mod e;
#[path = "日本.rs"] mod f;
#[path = "sub\x2fesc\u{61}pe.rs"] mod g;
#[allow(dead_code)] #[path = "sub//deep/c2.rs"] #[allow(unused)] mod h;
fn main() { p(a::n()); p(b::n()); p(c::n()); p(d::n()); p(e::n()); p(f::n()); p(g::n()); p(h::n()); }
