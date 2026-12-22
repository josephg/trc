mod m { pub fn f() {} }
mod n { use super::m::*; pub mod o { pub use super::super::m::*; } pub use self::o::*; pub fn g() { f() } }
fn main() { n::f(); n::g(); }
