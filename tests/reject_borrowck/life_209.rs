// E0310
#![allow(warnings)]
pub struct S<T>(&'static T); //~ ERROR
fn main() {}
