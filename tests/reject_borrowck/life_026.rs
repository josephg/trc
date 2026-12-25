// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a [u8], w: &'b [u8]) -> &'b u8 { &v[0] } //~ ERROR
fn main() {}
