// E0502
#![allow(warnings)]
fn f25() { let mut v = vec![1]; v[v.len() - 1] = 2; } //~ ERROR
fn main() {}
