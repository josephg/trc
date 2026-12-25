// lifetimes
#![allow(warnings)]
fn f<'a, 'b, F: Fn(&'a u8) -> &'a u8>(g: F, x: &'a u8) -> &'b u8 { g(x) } //~ ERROR
fn main() {}
