// lifetimes
#![allow(warnings)]
enum E<'a> { A(&'a str), B { s: &'a str } }
fn f<'a, 'b>(x: E<'a>, y: E<'b>) -> &'a str { match y { E::A(s) => s, E::B { s } => s } } //~ ERROR
fn main() {}
