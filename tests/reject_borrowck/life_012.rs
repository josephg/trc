// lifetimes
#![allow(warnings)]
struct P<'a>(&'a u8);
fn f<'a, 'b>(x: P<'a>, y: P<'b>) -> P<'a> { y } //~ ERROR
fn main() {}
