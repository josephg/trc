// lifetimes
#![allow(warnings)]
fn f() { let c = |x: &u8| x; } //~ ERROR
fn main() {}
