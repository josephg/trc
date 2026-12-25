// E0478
#![allow(warnings)]
pub struct N<'a: 'static>(&'a u8); pub struct S<'a>(N<'a>); //~ ERROR
fn main() {}
