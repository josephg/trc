// E0506
#![allow(warnings)]
fn f27() { let a0 = 0; let f = 1; let mut a1 = &a0; match (&a1,) { (&ref b0,) => { a1 = &f; drop(b0); } } } //~ ERROR
fn main() {}
