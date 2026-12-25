// lifetimes
#![allow(warnings)]
pub struct S<'a, 'b: 'a>(&'a u8, &'b u8);
fn f<'a, 'b>(x: &'a u8, y: &'b u8) { let z: Option<S<'a, 'b>> = None; } //~ ERROR
fn main() {}
