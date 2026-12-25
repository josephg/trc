// lifetimes
#![allow(warnings)]
struct S<'a, 'b>(&'a u8, &'b u8);
fn f<'a, 'b>(s: S<'a, 'b>, x: &'b u8) -> &'a u8 { x } //~ ERROR
fn main() {}
