// lifetimes
#![allow(warnings)]
pub struct S;
impl S {
fn a(self: &S, f: &u32) -> &u32 { f } } //~ ERROR
fn main() {}
