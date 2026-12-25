// E0621
#![allow(warnings)]
type A<'a> = &'a isize; type B<'a> = Box<A<'a>>; pub struct C<'a> { f: Box<B<'a>> }
impl<'a> C<'a> {
fn n(b: Box<B>) -> Self { C { f: b } } } //~ ERROR
fn main() {}
