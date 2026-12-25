// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a str, w: &'b str) -> Vec<&'a str> { w.split(',').collect() } //~ ERROR
fn main() {}
