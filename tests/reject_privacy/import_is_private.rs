mod m { pub fn f() {} }
mod n { use super::m::f; pub fn g() { f() } }
fn main() { n::g(); n::f(); }
