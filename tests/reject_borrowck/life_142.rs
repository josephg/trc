// lifetimes
#![allow(warnings)]
pub struct A<T, U = Vec<T>>(T, U);
fn f<'a, 'b>(x: A<&'a u8>, y: &'b u8) -> &'b u8 { x.1[0] } //~ ERROR
fn main() {}
