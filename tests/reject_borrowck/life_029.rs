// lifetimes
#![allow(warnings)]
trait T {}
impl<'a> T for &'a u8 {}
fn f<'a>(x: &'a u8) -> Box<dyn T> { Box::new(x) } //~ ERROR
fn main() {}
