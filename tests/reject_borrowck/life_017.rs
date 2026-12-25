// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: Option<&'a u8>, y: Option<&'b u8>) -> Option<&'a u8> { match y { Some(z) => Some(z), None => None } } //~ ERROR
fn main() {}
