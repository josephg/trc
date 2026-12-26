// E0506
#![allow(warnings)]
fn eat<T>(_: T) {}
fn f() { let mut n = 1; let v = vec![1]; let mut it = v.iter().map(|x| x + n); while let Some(x) = it.next() { n = 2; eat(x); } } //~ ERROR
fn main() {}
