mod m { mod n { pub struct S; impl S { pub(super) fn f(&self) {} } } pub fn s() -> n::S { n::S.f(); n::S } }
fn main() { m::s().f() }
