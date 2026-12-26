// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
pub fn whole<T: 'static>() {}
fn o<'a>() { return; let _x = whole::<&'a u32>(); } //~ ERROR
fn main() {}
