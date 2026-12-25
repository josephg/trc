// E0597
#![allow(warnings)]
use std::future::Future;
struct L<'a>(&'a mut Vec<u8>);
fn b(n: String) -> Option<impl Fn() -> usize> { Some(|| n.len()) } //~ ERROR
fn main() {}
