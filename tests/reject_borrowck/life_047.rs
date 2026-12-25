// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: Option<&'b u8>, y: &'a u8) -> Option<&'a u8> { let z = x?; Some(z) } //~ ERROR
fn main() {}
