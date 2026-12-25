// E0373
#![allow(warnings)]
use std::future::Future;
struct L<'a>(&'a mut Vec<u8>);
fn f(n: u8) -> Result<impl Iterator<Item = u8>, ()> { if n > 1 { return Err(()); } Ok((0..n).map(|x| x + n)) } //~ ERROR
fn main() {}
