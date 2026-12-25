// lifetimes
#![allow(warnings)]
pub trait D<'a> {} pub trait O: for<'a> D<'a> {}
impl<T> O for T where T: for<'a> D<'a> {}
impl<'d: 'a, 'a> D<'d> for &'a str {}
fn w<T: O>() {}
fn f() { w::<&'static str>(); } //~ ERROR
fn main() {}
