// E0700
#![allow(warnings)]
fn f(x: &Vec<u8>) ->
impl Iterator<Item = u8> { x.iter().map(|x| *x) } //~ ERROR
fn main() {}
