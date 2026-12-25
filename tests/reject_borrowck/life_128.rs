// lifetimes
#![allow(warnings)]
fn f(mut w: Vec<String>) { w.sort_by_key(|a| a); } //~ ERROR
fn main() {}
