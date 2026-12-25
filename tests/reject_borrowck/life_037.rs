// lifetimes
#![allow(warnings)]
fn f<'a, 'b>((a, b): (&'a u8, &'b u8)) -> &'a u8 { b } //~ ERROR
fn main() {}
