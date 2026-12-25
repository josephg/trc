// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
pub fn whole<T: 'static>() {}
fn d<'a>(x: &'a u8) -> &'static u8 { if *x > 1 { return &1; } x } //~ ERROR
fn main() {}
