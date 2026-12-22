mod m { fn f() {} pub mod n { pub use super::f; } }
fn main() { m::n::f(); }
