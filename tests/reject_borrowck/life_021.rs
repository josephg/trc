// lifetimes
#![allow(warnings)]
struct S<'a>(&'a u8);
impl<'a> S<'a> {
fn g(&self, o: &u8) -> &u8 { o } } //~ ERROR
fn main() {}
