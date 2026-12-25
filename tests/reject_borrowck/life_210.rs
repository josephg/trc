// E0491
#![allow(warnings)]
pub struct S<'a>(&'static &'a u8); //~ ERROR
fn main() {}
