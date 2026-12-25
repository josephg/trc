// E0502
#![allow(warnings)]
fn f() { let v: Vec<Vec<i32>> = vec![vec![1]]; let mut w = vec![2]; let l: Vec<&i32> = v.iter().chain(std::iter::once(&w)).filter_map(|x| x.first()).collect(); w.push(1); drop(l); } //~ ERROR
fn main() {}
