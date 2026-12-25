// E0621
#![allow(warnings)]
fn g<'a, F: Fn(&str) -> &str>(f: F, x: &str, y: &'a str) -> &'a str { f(x) } //~ ERROR
fn main() {}
