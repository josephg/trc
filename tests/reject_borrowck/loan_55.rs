// E0502
#![allow(warnings)]
fn f55() { let mut v = vec![1]; let r = Some(&v).map(|p| &p[0]); v.push(1); drop(r); } //~ ERROR
fn main() {}
