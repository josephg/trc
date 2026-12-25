// lifetimes
#![allow(warnings)]
pub trait F<'a> { const C: &'a u32; }
impl<'a, T> F<'a> for T { const C: &'a u32 = &22; }
fn f<'a>(_: &'a u32) -> &'static u32 { <() as F<'a>>::C } //~ ERROR
fn main() {}
