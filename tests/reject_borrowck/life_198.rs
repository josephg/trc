// E0310
#![allow(warnings)]
fn f(x:
impl Fn()) -> Box<dyn Fn()> { Box::new(x) } //~ ERROR
fn main() {}
