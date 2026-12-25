// lifetimes
#![allow(warnings)]
fn f() { let c = |x: &str, y: &mut Vec<&str>| y.push(x); let mut s = vec![]; c("a", &mut s); } //~ ERROR
fn main() {}
