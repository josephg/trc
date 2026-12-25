// E0502
#![allow(warnings)]
fn f26() { let mut v = vec![1]; for x in &v { if *x == 1 { v.push(1); } } } //~ ERROR
fn main() {}
