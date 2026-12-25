// lifetimes
#![allow(warnings)]
pub struct R<'a, 'b> { a: &'a u32, b: &'b u32 }
fn f(mut x: R, y: &u32) { x.b = y; } //~ ERROR
fn main() {}
