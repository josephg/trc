mod m { pub(crate) fn f() {} pub fn g() {} fn h() {} pub fn i() { h() } }
pub use m::*;
fn main() { f(); g(); i(); }
