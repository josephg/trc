// E0621
#![allow(warnings)]
fn f<'a, T: Clone>(x: &'a T, y: &T) -> &'a T { y } //~ ERROR
fn main() {}
