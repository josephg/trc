// E0506
#![allow(warnings)]
fn f49() { let mut x = 1; let mut p = &x; loop { x += 1; if *p > 3 { break; } p = &x; } } //~ ERROR
fn main() {}
