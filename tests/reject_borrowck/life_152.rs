// E0310
#![allow(warnings)]
fn s<T: 'static>() {}
fn f<A: Iterator<Item: Copy>>() { s::<A::Item>() } //~ ERROR
fn main() {}
