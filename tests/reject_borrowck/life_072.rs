// E0309
#![allow(warnings)]
fn f<'a, T>(x: &'a u8, y: T) -> Box<dyn Fn() + 'a> where T: Fn() { Box::new(y) } //~ ERROR
fn main() {}
