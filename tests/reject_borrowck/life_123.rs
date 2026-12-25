// lifetimes
#![allow(warnings)]
fn g<'a, 'b, F: Fn(&'a str) -> &'b str>(f: F, x: &'a str) -> &'a str { f(x) } //~ ERROR
fn main() {}
