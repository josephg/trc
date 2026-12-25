// E0502
#![allow(warnings)]
fn f32() { let mut v = vec![(1, 2)]; for (a, b) in v.iter() { v.clear(); drop(a); } } //~ ERROR
fn main() {}
