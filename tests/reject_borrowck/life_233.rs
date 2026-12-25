// lifetimes
#![allow(warnings)]
pub trait F<'a> { const C: &'a u32; }
impl<'a, T> F<'a> for T { const C: &'a u32 = &22; }
fn f<'a>(x: &'static u32) { match x { <() as F<'a>>::C => {} &_ => {} } } //~ ERROR
fn main() {}
