mod a { fn f() -> u8 { 1 } pub fn g() { f(); } }
mod b { pub fn f() -> u32 { 1 } }
use a::*; use b::*;
fn main() { let _x: u32 = f(); g(); }
