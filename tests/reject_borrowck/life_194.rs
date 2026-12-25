// E0700
#![allow(warnings)]
fn f<'a>(x: &'a u8) ->
impl Fn() -> u8 { move || *x } //~ ERROR
fn main() {}
