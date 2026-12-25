// E0506
#![allow(warnings)]
fn f11() { let mut x = 1; let mut c = || x += 1; x = 3; c(); } //~ ERROR
fn main() {}
