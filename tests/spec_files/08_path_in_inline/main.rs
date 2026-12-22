// `#[path]` on a file inside an inline module: relative to the directory of the inline module, which for x.rs lies in `x/`.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod i {
    #[path = "o.rs"] pub mod a;
    pub mod j { #[path = "../o.rs"] pub mod a; #[path = "o.rs"] pub mod b; }
}
mod x;
mod y;
fn main() { p(i::a::n()); p(i::j::a::n()); p(i::j::b::n()); p(x::i::a::n()); p(y::i::a::n()); }
