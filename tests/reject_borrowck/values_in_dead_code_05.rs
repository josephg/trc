// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
pub fn whole<T: 'static>() {}
fn h<'a>(x: &'a u8) -> &'static u8 { let y = match *x { 1 => return &1, _ => x }; y } //~ ERROR
fn main() {}
