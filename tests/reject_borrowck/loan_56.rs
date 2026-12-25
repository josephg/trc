// E0502
#![allow(warnings)]
fn f56() { fn id<T, U, F: FnOnce(T) -> U>(f: F, t: T) -> U { f(t) } let mut v = vec![1]; let r = id(|p| p, &v); v.push(1); drop(r); } //~ ERROR
fn main() {}
