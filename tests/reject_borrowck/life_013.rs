// lifetimes
#![allow(warnings)]
struct P<'a>(&'a u8);
fn f<'a, 'b>(x: P<'a>, y: P<'b>) -> P<'a> { P(y.0) } //~ ERROR
fn main() {}
