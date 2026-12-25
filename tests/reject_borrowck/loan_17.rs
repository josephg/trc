// E0502
#![allow(warnings)]
fn f17() { let mut v = vec![1]; let [a, ..] = &mut v[..] else { return }; let c = &v; *a = 1; } //~ ERROR
fn main() {}
