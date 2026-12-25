// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> [&'a u8; 2] { [y; 2] } //~ ERROR
fn main() {}
