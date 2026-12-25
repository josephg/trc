// lifetime
use std::fmt::Debug;
pub fn stat<T: 'static + Debug>(_: T) { }
fn i<'a>(x: &'a u8) -> &'static u8 { let Some(y) = Some(x) else { return &1 }; y } //~ ERROR
fn main() {}
