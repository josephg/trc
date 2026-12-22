mod a { pub mod b { pub struct S; impl S { pub(self) fn f(&self) {} } } pub fn g() { b::S.f(); } }
fn main() { a::g(); }
