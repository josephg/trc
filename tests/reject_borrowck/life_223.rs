// E0310
#![allow(warnings)]
pub trait A { type I: 'static; }
impl<T> A for Vec<T> { type I = T; } //~ ERROR
fn main() {}
