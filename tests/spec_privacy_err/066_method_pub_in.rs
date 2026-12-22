// E0624: a `pub(in ..)` method from outside
mod a { pub mod b { pub struct S; impl S { pub(in crate::a) fn m(&self) {} } } pub fn ok() { b::S.m() } }
mod c { pub fn f() { crate::a::b::S.m() } } //~
fn main() { a::ok(); c::f(); }
