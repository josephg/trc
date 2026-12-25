// lifetimes
#![allow(warnings)]
pub struct S(u32);
impl S { pub async
fn r(&self, f: &u32) -> &u32 { f } } //~ ERROR
fn main() {}
