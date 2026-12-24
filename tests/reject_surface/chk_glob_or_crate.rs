// error: `std` is ambiguous
mod m { pub mod std { pub struct X; } }
use m::*;
use std::fmt;
fn main() {}
