// lifetime
#![allow(warnings)]
fn e8(mut v: Vec<u8>) { let mut c = || { v.push(1); v.iter() }; } //~ ERROR
fn main() {}
