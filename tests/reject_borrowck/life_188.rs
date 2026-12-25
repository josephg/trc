// E0700
#![allow(warnings)]
pub trait B {}
impl<T> B for T {}
fn f(x: &u8) ->
impl B { x } //~ ERROR
fn main() {}
