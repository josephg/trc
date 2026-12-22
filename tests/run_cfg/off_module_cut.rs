// A module that is off, and has `}` in column 0: a compiler that cuts the source there must not take its items for those of the module around.
extern "C" { fn putchar(c: i32) -> i32; }
fn p(n: i32) { unsafe { putchar(48 + n); } }
mod z {
#[cfg(off)]
mod m {
pub fn a() -> i32 {
    7
}
pub fn b() -> i32 {
    7
}
pub mod k {
pub fn a() -> i32 {
    7
}
}
}
pub fn a() -> i32 {
    1
}
pub fn c() -> i32 {
    a() + b()
}
use super::b;
}
fn b() -> i32 {
    2
}
fn main() {
    p(z::a()); p(b()); p(z::c());
}
