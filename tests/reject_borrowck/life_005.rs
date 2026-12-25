// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &mut &'a u8, y: &'b u8) { *x = y; } //~ ERROR
fn main() {}
