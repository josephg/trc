// lifetime
#![allow(warnings)]
fn e7(mut v: Vec<u8>) { let mut c = move || { v.push(1); || v.len() }; } //~ ERROR
fn main() {}
