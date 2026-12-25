// E0700
#![allow(warnings)]
fn f<'a>(x: &'a u8) ->
impl Copy + use<> { x } //~ ERROR
fn main() {}
