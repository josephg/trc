// E0603: a `pub(in ..)` fn from outside
mod a { pub mod b { pub mod c { pub(in crate::a) fn f() {} } } pub fn g() { b::c::f() } }
mod d { pub fn f() { crate::a::b::c::f() } } //~
fn main() { a::g(); d::f(); }
