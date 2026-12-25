// lifetimes
#![allow(warnings)]
fn f(v: &mut Vec<&u8>, x: &u8) { v.push(x); } //~ ERROR
fn main() {}
