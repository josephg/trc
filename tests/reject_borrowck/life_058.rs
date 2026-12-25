// lifetimes
#![allow(warnings)]
use std::rc::Rc; trait T {}
impl T for &u8 {}
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> Rc<dyn T + 'a> { Rc::new(y) } //~ ERROR
fn main() {}
