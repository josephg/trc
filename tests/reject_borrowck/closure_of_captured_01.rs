// lifetime
#![allow(warnings)]
fn e1(v: Vec<String>) { let c = move || || v.len(); } //~ ERROR
fn main() {}
