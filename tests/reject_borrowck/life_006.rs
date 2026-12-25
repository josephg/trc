// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a mut &'b u8) -> &'a mut &'a u8 { x } //~ ERROR
fn main() {}
