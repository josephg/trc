// E0716
#![allow(warnings)]
fn f14() { let v: &Vec<i32>; v = &vec![1]; println!("{v:?}"); } //~ ERROR
fn main() {}
