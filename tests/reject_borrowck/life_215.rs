// E0309
#![allow(warnings)]
pub trait T1<'a> { type O; }
impl<'a, T> T1<'a> for Vec<T> { type O = &'a T; } //~ ERROR
fn main() {}
