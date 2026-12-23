#![allow(unused)]
struct N;
fn f() where &'static mut N: Copy {}
fn main() {}
