// E0503
#![allow(warnings)]
fn f8() { let mut x = 1; let a = &mut x; let y = x; *a = 2; let _ = y; } //~ ERROR
fn main() {}
