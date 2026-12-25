// lifetimes
#![allow(warnings)]
pub struct S<'a> { d: &'a u32 }
impl<'a> S<'a> {
fn b(self: &S<'a>, f: &u32) -> &u32 { f } } //~ ERROR
fn main() {}
