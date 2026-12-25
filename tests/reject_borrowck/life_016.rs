// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> Option<&'a u8> { Some(y) } //~ ERROR
fn main() {}
