// A `use` of a name that is a private macro and a public fn means the fn.
mod m { macro_rules! two_ { () => { 3 } } pub(super) use two_; }
mod a { pub mod b { pub(self) use crate::m::two_ as two; pub fn two() -> i32 { two!() } } pub mod c { pub use super::b::two as three; } }
use a::b::two;
fn main() { println!("{} {}", a::c::three(), two()); }
