// E0597
#![allow(warnings)]
use std::future::Future;
struct L<'a>(&'a mut Vec<u8>);
fn g(mut v: Vec<u8>) -> impl Iterator<Item = u8> { v.drain(..) } //~ ERROR
fn main() {}
