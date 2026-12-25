// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
fn g<'a>(x: &'a u8) -> &'static u8 { loop { break; x; } x } //~ ERROR
fn main() {}
