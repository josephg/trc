// E0603: a `pub(super)` import from the grandparent
mod x { pub fn f() {} }
mod a { pub mod b { pub(super) use crate::x::f; } pub fn g() { b::f() } }
fn main() {
    a::g();
    a::b::f(); //~
}
