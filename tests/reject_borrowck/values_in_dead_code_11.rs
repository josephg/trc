// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
pub fn whole<T: 'static>() {}
fn q<'a>(x: &'a u8) { return; stat::<&'a u8>(x); } //~ ERROR
fn main() {}
