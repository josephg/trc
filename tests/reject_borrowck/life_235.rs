// lifetimes
#![allow(warnings)]
pub trait Y { const X: i32; } pub struct A<'a>(&'a ());
impl Y for A<'static> { const X: i32 = 10; }
fn f<'a>(x: i32) { match x { A::<'a>::X..=A::<'static>::X => (), _ => () } } //~ ERROR
fn main() {}
