// lifetimes
#![allow(warnings)]
pub trait B {}
impl<T> B for T {}
fn f(x: &u8) ->
impl B + 'static { x } //~ ERROR
fn main() {}
