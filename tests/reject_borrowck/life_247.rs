// E0502
#![allow(warnings)]
fn f() { let mut w = vec![1, 2]; let l: Vec<&i32> = w.iter().map(|x: &i32| -> &i32 { x }).collect(); w.push(1); drop(l); } //~ ERROR
fn main() {}
