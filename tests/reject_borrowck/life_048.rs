// lifetimes
#![allow(warnings)]
struct L<'a> { s: &'a str }
impl<'a> L<'a> {
fn w<'q>(&'q mut self, o: &'q str) -> &'a str { self.s = o; self.s } } //~ ERROR
fn main() {}
