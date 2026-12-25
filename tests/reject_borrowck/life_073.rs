// E0521
#![allow(warnings)]
fn g(x: &'static str) {}
fn f(x: &str) { g(x) } //~ ERROR
fn main() {}
