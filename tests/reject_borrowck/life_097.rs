// E0621
#![allow(warnings)]
struct C<'a> { f: Box<dyn Fn(&'a str) -> &'a str + 'a> }
impl<'a> C<'a> {
fn g(&self, x: &str) -> &'a str { (self.f)(x) } } //~ ERROR
fn main() {}
