mod m { pub(crate) fn f() {} }
pub use m::f as g;
fn main() { g(); }
