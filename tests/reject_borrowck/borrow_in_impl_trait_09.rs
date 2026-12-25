// E0373
#![allow(warnings)]
fn r9(d: Vec<u8>, n: String) -> impl Iterator<Item = usize> { d.into_iter().map(|x| n.len()) } //~ ERROR
fn main() {}
