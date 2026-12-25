// E0506
#![allow(warnings)]
fn f43() { let mut x = 1; let mut v: Vec<&i32> = vec![]; v.push(&x); x = 2; v.clear(); } //~ ERROR
fn main() {}
