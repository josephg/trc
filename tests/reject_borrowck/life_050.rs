// lifetimes
#![allow(warnings)]
enum E<'a> { A(&'a str), B { s: &'a str } }
fn f<'a, 'b>(x: &'a str, y: &'b str) -> E<'a> { E::B { s: y } } //~ ERROR
fn main() {}
