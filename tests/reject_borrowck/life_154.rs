// lifetimes
#![allow(warnings)]
fn f(mut x: &u8, y: &u8) { x = y; } //~ ERROR
fn main() {}
