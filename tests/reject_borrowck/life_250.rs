// E0502
#![allow(warnings)]
fn f() { let mut w = vec![1, 2]; let l = Some(&w).map(|x| x); w.push(1); drop(l); } //~ ERROR
fn main() {}
