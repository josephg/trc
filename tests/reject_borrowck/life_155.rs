// lifetimes
#![allow(warnings)]
fn f(mut x: Box<&u8>, y: &u8) { *x = y; } //~ ERROR
fn main() {}
