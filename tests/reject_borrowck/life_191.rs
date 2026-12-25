// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a u8, y: &'b u8) ->
impl Copy + 'a { y } //~ ERROR
fn main() {}
