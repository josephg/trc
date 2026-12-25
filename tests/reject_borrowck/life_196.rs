// lifetimes
#![allow(warnings)]
fn f<'a>(x: &'a u8, z:
impl Into<String>) -> &'static u8 { x } //~ ERROR
fn main() {}
