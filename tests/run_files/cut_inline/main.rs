// Files named within inline modules that begin in another chunk (CHUNK), one of which has a directory of its own.
extern "C" { fn putchar(c: i32) -> i32; }
pub fn p(n: i32) { if n > 9 { p(n / 10); } unsafe { putchar(48 + n % 10); } }
mod a {
pub fn f() -> i32 {
    1
}
#[path = "other"]
pub mod b {
pub fn f() -> i32 {
    2
}
pub mod c {
pub fn f() -> i32 {
    3
}
pub mod x;
pub fn g() -> i32 {
    x::f()
}
}
pub mod y;
pub fn g() -> i32 {
    y::f() + super::f()
}
}
pub mod z;
pub fn g() -> i32 {
    z::f() + b::g()
}
}
mod z;
fn main() {
    p(a::f()); p(a::b::f()); p(a::b::c::f()); p(a::b::c::g()); p(a::b::g()); p(a::g()); p(z::f());
}
