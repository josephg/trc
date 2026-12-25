// E0309
#![allow(warnings)]
fn f<'a, T>(x: &'a u32, t: T) { let z: Option<&'a T> = None; } //~ ERROR
fn main() {}
