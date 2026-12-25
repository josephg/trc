// E0597
#![allow(warnings)]
fn f36() { fn g(_: &'static i32) {} let x = 1; g(&x); } //~ ERROR
fn main() {}
