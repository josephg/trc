// E0309
#![allow(warnings)]
fn o<'a, T: 'a>() {}
fn i<'a, T>(x: T, y: &'a u8) { o::<'a, T>(); } //~ ERROR
fn main() {}
