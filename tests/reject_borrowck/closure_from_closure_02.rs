// E0373
#![allow(warnings)]
pub fn eat<T>(t: T) {}
fn c(v: &[u8]) { let c = || { let n = 1; || n }; eat(c()()); } //~ ERROR
fn main() {}
