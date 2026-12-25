// lifetimes
#![allow(warnings)]
fn f() { let mut v = vec![1]; let c = |a, b| std::cmp::Ord::cmp(a, b); v.sort_by(c); } //~ ERROR
fn main() {}
