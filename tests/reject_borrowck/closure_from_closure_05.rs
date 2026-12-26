// E0373
#![allow(warnings)]
pub fn eat<T>(t: T) {}
fn k(v: &[Vec<u8>]) -> usize { v.iter().map(|a| { let n = a.len() as u8; a.iter().map(|x| x + n) }).count() } //~ ERROR
fn main() {}
