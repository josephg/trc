// lifetimes
#![allow(warnings)]
fn f(v: Vec<String>) -> Vec<usize> { (0..3).map(move |i| &v[i]).map(|s| s.len()).collect() } //~ ERROR
fn main() {}
