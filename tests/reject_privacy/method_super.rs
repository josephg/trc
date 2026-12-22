mod m { pub mod n { pub struct S; impl S { pub(super) fn f(&self) {} } } pub fn g() { n::S.f(); } }
fn main() { m::g(); m::n::S.f(); }
