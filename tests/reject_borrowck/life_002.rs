// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { if *x == 1 { x } else { y } } //~ ERROR
fn main() {}
