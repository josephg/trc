// `#[path]` on an inline module names its directory.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
#[path = "dir"] mod i {
    pub mod a;
    #[path = "o.rs"] pub mod b;
    pub mod j { pub mod a; }
    #[path = "elsewhere"] pub mod k { pub mod a; }
}
#[path = "."] mod dot { pub mod a; }
#[path = "p/q"] mod two { pub mod a; }
fn main() { p(i::a::n()); p(i::b::n()); p(i::j::a::n()); p(i::k::a::n()); p(dot::a::n()); p(two::a::n()); }
