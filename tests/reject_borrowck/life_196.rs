// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(mut x:
impl Iterator<Item = &'a u8>, y: &'b u8) -> &'b u8 { x.next().unwrap() } //~ ERROR
fn main() {}
