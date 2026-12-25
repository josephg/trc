// E0373
#![allow(warnings)]
pub fn eat<T>(t: T) {}
fn a(v: &[u8]) { let c = |n: u8| v.iter().map(|x| x + n); } //~ ERROR
fn main() {}
