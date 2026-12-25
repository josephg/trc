// lifetimes
#![allow(warnings)]
fn g<'a, 'b, F: Fn(&'b str)>(f: F, x: &'a str) { f(x) } //~ ERROR
fn main() {}
