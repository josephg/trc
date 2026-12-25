// lifetimes
#![allow(warnings)]
struct R<'a, 'b>(&'a mut &'b u8);
impl<'a, 'b> R<'a, 'b> {
fn g<'c>(&'c mut self) -> R<'a, 'b> { R(&mut *self.0) } } //~ ERROR
fn main() {}
