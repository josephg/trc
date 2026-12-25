// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
fn n<'a>(x: &'a u8) -> Option<&'static u8> { Some(1)?; Some(x) } //~ ERROR
fn main() {}
