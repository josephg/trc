// E0506
#![allow(warnings)]
fn f4() { let mut x = 1; let a = &x; x = 2; println!("{a}"); } //~ ERROR
fn main() {}
