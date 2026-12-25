// lifetimes
#![allow(warnings)]
enum E<'a> { A(String), B(&'a str) }
fn f<'a, 'b>(x: &'b E<'a>) -> &'a str { match x { E::A(s) => s, E::B(s) => s } } //~ ERROR
fn main() {}
