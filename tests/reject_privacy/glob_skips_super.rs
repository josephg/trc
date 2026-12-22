mod m { pub mod n { pub(super) fn f() {} } pub fn g() { n::f() } }
use m::n::*;
fn main() { m::g(); f(); }
