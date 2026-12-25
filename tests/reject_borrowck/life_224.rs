// E0477
#![allow(warnings)]
pub trait A<'a> { type I: 'a; }
impl<'x, 'y> A<'x> for &'y u8 { type I = &'y u8; } //~ ERROR
fn main() {}
