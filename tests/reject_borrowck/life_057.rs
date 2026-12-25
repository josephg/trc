// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) { let v: &'a u8 = y; } //~ ERROR
fn main() {}
