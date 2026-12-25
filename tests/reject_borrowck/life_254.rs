// lifetimes
#![allow(warnings)]
pub trait F<X> {}
impl<'a> F<&'a u8> for &'a u32 {}
fn w<T>() where T: for<'a> F<&'a u8> {}
fn f<'a>() { w::<&'a u32>(); } //~ ERROR
fn main() {}
