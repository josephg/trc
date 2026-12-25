// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
fn e<'a>(x: &'a u8) -> &'static u8 { return x; x } //~ ERROR
fn main() {}
