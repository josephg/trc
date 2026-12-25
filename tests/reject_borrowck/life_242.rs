// E0502
#![allow(warnings)]
fn f() { let mut w = vec![1, 2]; let l: Vec<&i32> = w.iter().scan(0, |a, x| { *a += 1; Some(x) }).collect(); w.push(1); drop(l); } //~ ERROR
fn main() {}
