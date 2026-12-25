// lifetime
#![allow(warnings)]
fn e3(v: Vec<String>) { let c = move || &v; } //~ ERROR
fn main() {}
