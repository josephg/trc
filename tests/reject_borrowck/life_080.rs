// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a u8, w: &'b u8) -> Option<&'a u8> { Some(1).map(|_| w) } //~ ERROR
fn main() {}
