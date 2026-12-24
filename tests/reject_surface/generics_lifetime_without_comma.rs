struct A<'a, T>(&'a T);
fn f<'a T>(_: &'a u8) {} //~ ERROR
fn main() {}
