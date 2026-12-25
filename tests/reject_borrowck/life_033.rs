// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a str, y: &'b str) -> &'a str { if x.is_empty() { "a" } else { y.trim() } } //~ ERROR
fn main() {}
