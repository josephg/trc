// Macros expand to private access where that is allowed: `$crate` paths, private fields in the module, definitions with `$vis`.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
mod a {
    pub struct S { v: i64 }
    macro_rules! get { ($s:expr) => { $s.v } }
    macro_rules! make { ($v:expr) => { $crate::a::S { v: $v } } }
    macro_rules! st { ($(#[$m:meta])* $v:vis struct $n:ident { $($fv:vis $f:ident),* }) => { $(#[$m])* $v struct $n { $($fv $f: i64),* } impl $n { $v fn new() -> Self { $n { $($f: 3),* } } $v fn sum(&self) -> i64 { 0 $(+ self.$f)* } } } }
    pub fn go() -> i64 { let s = make!(5); get!(s) + get!(make!(1)) }
    st! { #[allow(dead_code)] pub struct Gen { pub x, y, pub(crate) z } }
    st! { struct Own { q } }
    pub fn own() -> i64 { Own::new().sum() }
    pub mod b { pub fn go() -> i64 { get!(make!(6)) } }
    pub(crate) use make;
}
macro_rules! call { ($p:path) => { $p() } }
fn main() { p(a::go()); let g = a::Gen::new(); p(g.sum() + g.x + g.z); p(a::own()); p(a::b::go()); p(call!(a::go)); }
