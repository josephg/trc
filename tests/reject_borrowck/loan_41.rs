// E0597
#![allow(warnings)]
fn f41() { let x = 1; let f: fn(&'static i32) = |_| {}; f(&x); } //~ ERROR
fn main() {}
