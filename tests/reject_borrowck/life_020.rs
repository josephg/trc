// lifetimes
#![allow(warnings)]
use std::cell::Cell;
fn f<'a, 'b: 'a>(x: Cell<&'b u8>) -> Cell<&'a u8> { x } //~ ERROR
fn main() {}
