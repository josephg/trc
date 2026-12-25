// E0521
#![allow(warnings)]
fn f() { let mut v = vec![]; let mut c = |x: &u8| { v.push(x); }; c(&1); } //~ ERROR
fn main() {}
