// E0477
#![allow(warnings)]
pub trait A { type I<'a>: 'a; }
impl<'b> A for &'b () { type I<'a> = &'b (); } //~ ERROR
fn main() {}
