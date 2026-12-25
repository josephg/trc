// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &[&'b u8], y: &'a u8) -> &'a u8 { for (i, x) in v.iter().enumerate() { return x; } y } //~ ERROR
fn main() {}
