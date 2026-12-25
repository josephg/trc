// lifetime
#![allow(warnings)]
fn e9(v: &mut Vec<u8>) { let mut c = || || v.push(1); } //~ ERROR
fn main() {}
