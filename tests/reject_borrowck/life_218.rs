// E0310
#![allow(warnings)]
pub struct S<T>(fn(&'static T)); //~ ERROR
fn main() {}
