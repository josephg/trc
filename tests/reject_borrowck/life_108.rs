// lifetimes
#![allow(warnings)]
fn f() { let x = 0; let c = move || &x; c(); } //~ ERROR
fn main() {}
