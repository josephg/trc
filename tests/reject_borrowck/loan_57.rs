// E0502
#![allow(warnings)]
fn f57() { let mut v = vec![1]; let mut o: Vec<&Vec<i32>> = vec![]; { let mut f = |p| o.push(p); f(&v); } v.push(1); drop(o); } //~ ERROR
fn main() {}
