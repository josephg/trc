// E0310
#![allow(warnings)]
pub struct N<T: 'static>(T); pub struct S<T>(N<T>); //~ ERROR
fn main() {}
