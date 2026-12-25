// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> (&'a u8, &'b u8) { (y, x) } //~ ERROR
fn main() {}
