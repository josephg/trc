// E0521
#![allow(warnings)]
fn one<'x: 'x>(x: &'x u32) {}
fn f<'a>(x: &'a u32) { one::<'static>(x); } //~ ERROR
fn main() {}
