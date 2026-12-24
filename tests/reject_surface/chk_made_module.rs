// error: `std` is ambiguous
macro_rules! m { () => { mod std { pub struct Io; } } }
m!();
use std::io;
fn main() {}
