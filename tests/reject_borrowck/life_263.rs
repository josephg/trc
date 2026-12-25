// E0282
#![allow(warnings)]
fn f() { let v = vec![1]; let c = |x| x + 1; let l: Vec<i32> = v.iter().map(c).collect(); let p = |x| *x > 1; let q = v.iter().any(p); } //~ ERROR
fn main() {}
