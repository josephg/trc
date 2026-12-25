// lifetimes
#![allow(warnings)]
pub struct A<'a>(&'a ());
impl A<'static> { const IC: i32 = 10; }
fn f<'a>(x: i32) { A::<'a>::IC; } //~ ERROR
fn main() {}
