// E0603: a `pub(super)` fn from the grandparent
mod a { pub mod b { pub(super) fn f() {} } pub fn g() { b::f() } }
fn main() {
    a::g();
    a::b::f(); //~
}
