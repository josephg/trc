// E0621
#![allow(warnings)]
pub struct A<T, const N: usize = 2>([T; N]);
fn f<'a>(x: A<&'a u8>, y: &u8) -> &'a u8 { y } //~ ERROR
fn main() {}
