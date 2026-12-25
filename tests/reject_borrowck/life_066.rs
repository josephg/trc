// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &Vec<&'b u8>, y: &'a u8) -> &'a u8 { v[0] } //~ ERROR
fn main() {}
