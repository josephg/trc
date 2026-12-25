// lifetimes
#![allow(warnings)]
fn f<'a, 'b, I: Iterator<Item = &'a u8>>(i: I, y: &'b u8) -> Vec<&'b u8> { let mut v = vec![]; for x in i { v.push(x); } v } //~ ERROR
fn main() {}
