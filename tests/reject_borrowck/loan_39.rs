// E0597
#![allow(warnings)]
fn f39() { static mut S: &i32 = &1; let x = 1; unsafe { S = &x; } } //~ ERROR
fn main() {}
