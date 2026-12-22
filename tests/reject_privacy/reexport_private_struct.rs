mod m { struct S; pub mod n { pub use super::S; } }
fn main() { let _s = m::n::S; }
