// E0521
#![allow(warnings)]
fn g(x: &'static u8) {}
fn f<'a>(x: &'a u8) { g(x) } //~ ERROR
fn main() {}
