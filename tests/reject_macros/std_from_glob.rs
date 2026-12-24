mod other { pub mod std { pub use crate::nothing as panic; } }
#[macro_export] macro_rules! nothing { () => {} }
mod m { use crate::other::*; pub fn f() { std::panic!(); } }
fn main() { m::f(); }
