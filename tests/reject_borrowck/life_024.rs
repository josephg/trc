// E0621
#![allow(warnings)]
fn f<'a>(v: &mut Vec<&'a u8>, x: &u8) { v.push(x); } //~ ERROR
fn main() {}
