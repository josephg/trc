// E0621
#![allow(warnings)]
fn f<'a>(x: &'a u8, y: &u8) -> &'a u8 { y } //~ ERROR
fn main() {}
