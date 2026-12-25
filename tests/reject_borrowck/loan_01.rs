// E0502
#![allow(warnings)]
fn f1() { let mut v = vec![1]; let a = &v[0]; v.push(2); println!("{a}"); } //~ ERROR
fn main() {}
