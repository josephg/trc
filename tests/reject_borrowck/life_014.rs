// lifetimes
#![allow(warnings)]
struct P<'a> { x: &'a u8 }
fn f<'a, 'b>(x: P<'a>, y: P<'b>) -> P<'a> { P { x: y.x } } //~ ERROR
fn main() {}
