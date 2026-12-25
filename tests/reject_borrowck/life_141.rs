// lifetimes
#![allow(warnings)]
pub struct A<'a, T = &'static u8>(&'a u8, T);
fn f<'a>(x: A<'a>) -> &'static u8 { x.0 } //~ ERROR
fn main() {}
