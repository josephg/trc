// E0597
#![allow(warnings)]
use std::future::Future;
struct L<'a>(&'a mut Vec<u8>);
fn a(n: String) -> impl AsRef<str> { let r = &n; r.as_str() } //~ ERROR
fn main() {}
