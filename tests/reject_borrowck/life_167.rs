// E0521
#![allow(warnings)]
fn one<'x, T: 'x>(x: &'x T) {}
fn f<'a>(x: &'a u32) { one::<'static, u32>(x); } //~ ERROR
fn main() {}
