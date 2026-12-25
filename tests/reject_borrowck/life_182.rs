// lifetimes
#![allow(warnings)]
use std::cell::Cell; pub struct F<'a: 'b, 'b> { x: Cell<&'a u32>, y: Cell<&'b u32> }
fn f<'a, 'b>(x: Cell<&'a u32>, y: Cell<&'b u32>) { let z = F { x, y }; } //~ ERROR
fn main() {}
