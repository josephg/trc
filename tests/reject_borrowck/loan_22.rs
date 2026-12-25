// E0716
#![allow(warnings)]
fn f22() { let x: &'static bool = &(5_i32.is_negative()); } //~ ERROR
fn main() {}
