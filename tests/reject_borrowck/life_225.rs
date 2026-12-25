// E0477
#![allow(warnings)]
pub trait A { type I<'a, 'b>: 'b; }
impl A for u8 { type I<'x, 'y> = &'x u8; } //~ ERROR
fn main() {}
