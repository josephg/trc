// E0621
#![allow(warnings)]
struct S<'a> { v: Vec<&'a str> }
impl<'a> S<'a> {
fn p(&mut self, x: &'a str) -> &mut Self { self.v.push(x); self }
fn q(&mut self, x: &str) { self.v.push(x); } } //~ ERROR
fn main() {}
