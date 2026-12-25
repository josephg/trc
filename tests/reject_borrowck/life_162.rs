// lifetimes
#![allow(warnings)]
pub struct S;
impl S {
fn a(self: Box<Box<&mut Self>>, f: &u32) -> &u32 { f } } //~ ERROR
fn main() {}
