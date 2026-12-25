// lifetimes
#![allow(warnings)]
fn f(mut x: (&u8, u8), y: &u8) { let (ref mut a, _) = x; *a = y; } //~ ERROR
fn main() {}
