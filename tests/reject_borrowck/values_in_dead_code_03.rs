// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
fn f<'a>(x: &'a u8) -> &'static u8 { loop { if *x > 2 { break; } } x } //~ ERROR
fn main() {}
