// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a String, y: &'b String) -> &'a str { y } //~ ERROR
fn main() {}
