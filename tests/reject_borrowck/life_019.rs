// lifetimes
#![allow(warnings)]
use std::cell::Cell;
fn f<'a, 'b: 'a>(x: &'a Cell<&'b u8>) -> &'a Cell<&'a u8> { x } //~ ERROR
fn main() {}
