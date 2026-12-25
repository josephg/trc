// lifetimes
#![allow(warnings)]
pub async
fn g<'a, 'b>(x: &'a u32, y: &'b u32) -> &'a u32 { if *x > 1 { return y; } x } //~ ERROR
fn main() {}
