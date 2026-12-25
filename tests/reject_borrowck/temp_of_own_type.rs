// E0716
#![allow(warnings)]
fn eat<T>(_: T) {}
#[derive(Clone, Copy)] struct N(i32); fn mk() -> N { N(1) } fn f() { let r; r = &mk(); eat(r); } //~ ERROR
fn main() {}
