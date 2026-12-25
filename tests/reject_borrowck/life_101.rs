// E0621
#![allow(warnings)]
struct S<'a> { v: Vec<&'a str> }
impl<'a> S<'a> {
fn g(&mut self, o: Option<&str>) { o.map(|x| self.v.push(x)); } } //~ ERROR
fn main() {}
