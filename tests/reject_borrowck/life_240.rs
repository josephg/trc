// E0502
#![allow(warnings)]
fn f() { let mut w = vec![vec![1, 2]]; let l: Vec<&i32> = w.iter().flat_map(|x| x.iter()).collect(); w.push(vec![]); drop(l); } //~ ERROR
fn main() {}
