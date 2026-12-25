// E0502
#![allow(warnings)]
fn f() { let mut w = vec![1, 2]; let l = w.iter().map(|x| (x, 1)).next(); w.push(1); drop(l); } //~ ERROR
fn main() {}
