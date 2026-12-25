// lifetime
#![allow(warnings)]
fn e2(v: Vec<String>) { let c = move || v.iter(); } //~ ERROR
fn main() {}
