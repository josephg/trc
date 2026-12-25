// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a str, w: &'b str) -> Vec<&'a str> { w.split(',').map(|x| x.trim()).collect() } //~ ERROR
fn main() {}
