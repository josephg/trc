// lifetimes
#![allow(warnings)]
fn f() { let mut x = 0; let mut c = || &mut x; } //~ ERROR
fn main() {}
