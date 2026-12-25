// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { let c = |z: u8| z; c(1); y } //~ ERROR
fn main() {}
