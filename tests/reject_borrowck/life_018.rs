// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> Box<&'a u8> { Box::new(y) } //~ ERROR
fn main() {}
