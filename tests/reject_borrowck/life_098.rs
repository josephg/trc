// E0621
#![allow(warnings)]
fn f<'a, F: Fn(&'a str)>(x: &str, g: F) { g(x) } //~ ERROR
fn main() {}
