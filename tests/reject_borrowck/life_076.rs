// lifetimes
#![allow(warnings)]
struct S<'a> { v: Vec<&'a str> }
impl<'a> S<'a> {
fn m(&self) -> Option<&'a &'a str> { self.v.last() } } //~ ERROR
fn main() {}
