// lifetimes
#![allow(warnings)]
struct S<'a> { v: Vec<&'a str> }
impl<'a> S<'a> {
fn g(&self) -> Option<&'a &'a str> { self.v.first().map(|x| x) } } //~ ERROR
fn main() {}
