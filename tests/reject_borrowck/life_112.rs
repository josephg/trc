// lifetimes
#![allow(warnings)]
static mut S: &str = "a";
fn f(x: &str) { unsafe { S = x; } } //~ ERROR
fn main() {}
