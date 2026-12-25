// E0310
#![allow(warnings)]
trait X {}
impl X for u8 {}
fn f<'a, T: X>(x: T) -> Box<dyn X + 'static> { Box::new(x) as Box<dyn X + 'static> } //~ ERROR
fn main() {}
