mod a { pub mod b { pub mod c { pub struct S; impl S { pub(in crate::a) fn f(&self) {} } } } pub fn g() { b::c::S.f(); } }
fn main() { a::g(); a::b::c::S.f(); }
