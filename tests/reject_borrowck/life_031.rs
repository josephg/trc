// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: fn(&'a u8), y: &'b u8) -> fn(&'b u8) { x } //~ ERROR
fn main() {}
