// E0515
#![allow(warnings)]
pub fn foo(_: impl FnOnce(&u32) -> &u32) {} pub fn foo2<F: for<'z> FnOnce(&'z isize) -> &'z isize>(_: F) {} pub fn foo3(_: impl Fn(&u32, &u32) -> u8) {} pub fn it<I: Iterator<Item = u8>>(i: I) {}
fn g(v: Vec<String>) -> Vec<&'static str> { v.iter().map(|s| s.as_str()).collect() } //~ ERROR
fn main() {}
