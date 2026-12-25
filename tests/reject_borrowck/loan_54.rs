// E0502
#![allow(warnings)]
fn f54() { let mut v = vec![1]; let r = Some(&v).map(|p| p); v.push(1); drop(r); } //~ ERROR
fn main() {}
