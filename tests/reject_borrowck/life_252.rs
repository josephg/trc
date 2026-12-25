// E0506
#![allow(warnings)]
fn f() { let (mut u, mut w) = (1, 2); let g = |x| x; let a = g(&u); let b = g(&w); w = 3; drop(a); } //~ ERROR
fn main() {}
