// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a u8, w: &'b u8) -> Box<dyn Fn() -> u8 + 'a> { let c = move || *w; Box::new(move || c()) } //~ ERROR
fn main() {}
