// lifetimes
#![allow(warnings)]
fn id<T>(t: T) -> T { t }
fn f<'a, 'b>(x: &'a u8, y: &'b u8) -> &'a u8 { id(y) } //~ ERROR
fn main() {}
