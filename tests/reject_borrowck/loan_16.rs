// E0597
#![allow(warnings)]
fn f16() { let x = 1; let y: &'static i32 = &x; } //~ ERROR
fn main() {}
