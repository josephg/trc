// E0477
#![allow(warnings)]
pub struct N<T: 'static>(T); pub struct S<'a>(N<&'a u8>); //~ ERROR
fn main() {}
