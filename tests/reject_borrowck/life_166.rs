// E0521
#![allow(warnings)]
fn same<T>(x: T) -> T { x }
fn f<'a>(x: &'a u32) { same::<&'static u32>(x); } //~ ERROR
fn main() {}
