// E0502
#![allow(warnings)]
fn f9() { let mut v = vec![1]; for x in &v { v.push(*x); } } //~ ERROR
fn main() {}
