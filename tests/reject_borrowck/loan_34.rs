// E0502
#![allow(warnings)]
fn f34() { let mut v = vec![1]; let _ = match v.first() { Some(x) => { v.push(1); *x } None => 0 }; } //~ ERROR
fn main() {}
