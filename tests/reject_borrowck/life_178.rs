// E0621
#![allow(warnings)]
type A<'a> = &'a isize;
fn f<'b>(x: A, y: &'b isize) -> A<'b> { x } //~ ERROR
fn main() {}
