mod m { pub mod n { pub(super) fn f() {} } pub fn g() { n::f() } }
fn main() { m::g(); m::n::f(); }
