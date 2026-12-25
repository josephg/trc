// lifetimes
#![allow(warnings)]
fn two<'x: 'x, 'y: 'y>(x: &'x u32, y: &'y u32) {}
fn f<'a, 'b>(x: &'a u32, y: &'b u32) { two::<'b, 'a>(x, y); } //~ ERROR
fn main() {}
