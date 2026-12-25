// E0506
#![allow(warnings)]
fn f44() { let mut x = 1; let y = 2; let c = std::cell::Cell::new(&y); c.set(&x); x = 2; c.get(); } //~ ERROR
fn main() {}
