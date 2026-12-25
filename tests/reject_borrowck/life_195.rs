// E0621
#![allow(warnings)]
fn f<'a>(x:
impl Fn(&'a u8), y: &u8) { x(y) } //~ ERROR
fn main() {}
