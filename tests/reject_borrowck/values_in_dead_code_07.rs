// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
pub fn whole<T: 'static>() {}
fn j<'a>(x: &'a u8) -> &'static u8 { return &1; let f = |y: &u8| -> &'static u8 { y }; f(x) } //~ ERROR
fn main() {}
