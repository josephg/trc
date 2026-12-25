// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: Result<&'a u8, &'b u8>) -> &'a u8 { match x { Ok(a) => a, Err(b) => b } } //~ ERROR
fn main() {}
