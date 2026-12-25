// lifetimes
#![allow(warnings)]
pub struct F<'a>(&'a u32);
impl<'a> F<'a> { const C: &'a u32 = &22; }
fn f<'a>(_: &'a u32) -> &'static u32 { F::<'a>::C } //~ ERROR
fn main() {}
