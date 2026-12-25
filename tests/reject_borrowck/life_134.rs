// lifetimes
#![allow(warnings)]
fn h<F: FnOnce(&mut Vec<u8>) -> R, R>(f: F) -> R { f(&mut vec![]) }
fn f() { h(|v| v.iter()); } //~ ERROR
fn main() {}
