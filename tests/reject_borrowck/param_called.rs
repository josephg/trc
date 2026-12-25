// A call of a parameter asks for what its bound says.
#![allow(warnings)]
use std::cell::Cell;
fn f<'a, 'b, F: FnOnce(Cell<&'a u8>)>(g: F, x: Cell<&'b u8>) {
    g(x) //~ ERROR
}
fn main() {}
