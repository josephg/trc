// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: Vec<&'b u8>, y: &'a u8) -> &'a u8 { for x in v { return x; } y } //~ ERROR
fn main() {}
