// lifetime
#![allow(warnings)]
pub fn eat<T>(t: T) {}
fn i(mut v: Vec<u8>) { let mut c = || || v.push(1); } //~ ERROR
fn main() {}
