// lifetimes
#![allow(warnings)]
pub trait F<'a> { const C: &'a u32; }
fn f<'a, T: F<'a>>() -> &'static u32 { <T as F<'a>>::C } //~ ERROR
fn main() {}
