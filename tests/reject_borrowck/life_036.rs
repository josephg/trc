// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: (&'a u8, &'b u8)) -> &'a u8 { let (a, b) = x; b } //~ ERROR
fn main() {}
