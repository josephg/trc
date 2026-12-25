// E0502
#![allow(warnings)]
fn f31() { let mut v = vec![1]; if let Some(x) = v.iter().next() { v.clear(); drop(x); } } //~ ERROR
fn main() {}
