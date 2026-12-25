// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a Vec<u8>, w: &'b Vec<u8>) -> &'b u8 { &v[0] } //~ ERROR
fn main() {}
