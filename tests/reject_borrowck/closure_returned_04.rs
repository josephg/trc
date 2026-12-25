// E0373
#![allow(warnings)]
use std::future::Future;
struct L<'a>(&'a mut Vec<u8>);
fn e(n: u8) -> impl Future<Output = u8> { async { n } } //~ ERROR
fn main() {}
