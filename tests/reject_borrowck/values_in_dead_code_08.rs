// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
pub fn whole<T: 'static>() {}
fn l<'a>(x: &'a u8) -> &'static u8 { *x > 1 && return &2; x } //~ ERROR
fn main() {}
