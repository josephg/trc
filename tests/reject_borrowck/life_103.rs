// E0621
#![allow(warnings)]
struct S { v: Vec<String> }
impl S {
fn g<'a>(&'a self, k: &str) -> Box<dyn Iterator<Item = &'a String> + 'a> { Box::new(self.v.iter().filter(move |x| *x == k)) } } //~ ERROR
fn main() {}
