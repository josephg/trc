// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u32, y: &'b u32) { let z: Option<&'b &'a u32> = None; } //~ ERROR
fn main() {}
