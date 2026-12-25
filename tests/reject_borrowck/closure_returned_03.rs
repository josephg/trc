// E0373
#![allow(warnings)]
use std::future::Future;
struct L<'a>(&'a mut Vec<u8>);
fn c(n: u8) -> (u8, impl Fn() -> u8) { (n, || n) } //~ ERROR
fn main() {}
