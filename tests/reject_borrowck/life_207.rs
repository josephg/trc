// E0700
#![allow(warnings)]
pub trait S1<'a> {}
impl<'a> S1<'a> for &'a u32 {} pub trait P {}
impl P for &u32 {}
fn f(x: &u32) ->
impl P { x } //~ ERROR
fn main() {}
