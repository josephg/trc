// lifetimes
#![allow(warnings)]
fn f(mut w: Vec<String>) { w.sort_by_key(|a| a.as_str()); } //~ ERROR
fn main() {}
