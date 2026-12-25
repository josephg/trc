// lifetimes
#![allow(warnings)]
pub struct R<'a> { a: &'a u32 }
fn f(mut x: Vec<R>, y: R) { x.push(y); } //~ ERROR
fn main() {}
