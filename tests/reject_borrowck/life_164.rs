// lifetimes
#![allow(warnings)]
fn same<T>(x: T) -> T { x }
fn f<'a, 'b>(x: &'a u32) { same::<&'b u32>(x); } //~ ERROR
fn main() {}
