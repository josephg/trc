// lifetime
#![allow(warnings)]
fn f1(v: Vec<String>) { let c = move || async { v.len() }; let d = c(); } //~ ERROR
fn main() {}
