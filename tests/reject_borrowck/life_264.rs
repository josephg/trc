// E0282
#![allow(warnings)]
fn f() { let v = vec![1]; let p = |x| **x > 1; let l: Vec<&i32> = v.iter().filter(p).collect(); } //~ ERROR
fn main() {}
