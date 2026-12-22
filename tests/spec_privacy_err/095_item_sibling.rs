// E0603: a private fn of a sibling, through `super`
mod a { fn f() {} pub fn g() { f() } }
mod b { pub fn g() { super::a::f() } } //~
fn main() { a::g(); b::g(); }
