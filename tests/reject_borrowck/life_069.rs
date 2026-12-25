// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: Box<&'b u8>, y: &'a u8) -> &'a u8 { *v } //~ ERROR
fn main() {}
