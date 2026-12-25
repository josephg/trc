// lifetimes
#![allow(warnings)]
fn f<'a>(x: &'a u8) -> &'static u8 { x } //~ ERROR
fn main() {}
