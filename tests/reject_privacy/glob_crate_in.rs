mod m { pub fn f() {} }
mod a { pub mod n { pub(super) use super::super::m::*; } pub fn g() { n::f() } }
fn main() { a::g(); a::n::f(); }
