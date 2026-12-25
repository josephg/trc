// E0597
#![allow(warnings)]
fn f10() { let mut v: Vec<&i32> = vec![]; loop { let x = 1; v.push(&x); if v.len() > 3 { break; } } } //~ ERROR
fn main() {}
