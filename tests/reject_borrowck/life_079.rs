// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a u8, w: &'b u8) -> Box<dyn Fn() -> u8 + 'a> { Box::new(move || *w) } //~ ERROR
fn main() {}
