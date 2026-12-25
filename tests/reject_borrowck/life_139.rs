// lifetimes
#![allow(warnings)]
pub struct A<'a, T = &'a u8>(&'a u8, T);
fn f<'a, 'b>(x: A<'a>, y: &'b u8) -> &'b u8 { x.1 } //~ ERROR
fn main() {}
