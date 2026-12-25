// E0477
#![allow(warnings)]
pub trait A { type I<'a>: 'static; }
impl A for () { type I<'a> = &'a (); } //~ ERROR
fn main() {}
