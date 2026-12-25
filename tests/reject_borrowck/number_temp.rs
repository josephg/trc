// E0716
#![allow(warnings)]
fn eat<T>(_: T) {}
fn f() { let r: &i32; r = &(id(1) + 2); println!("{r}"); } fn id(x: i32) -> i32 { x } //~ ERROR
fn main() {}
