// E0309
#![allow(warnings)]
pub trait T1 { type O<'a>; }
impl<T> T1 for Vec<T> { type O<'a> = &'a T; } //~ ERROR
fn main() {}
