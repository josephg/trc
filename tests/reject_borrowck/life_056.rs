// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) { let mut v: Vec<&'a u8> = vec![]; v.push(y); } //~ ERROR
fn main() {}
