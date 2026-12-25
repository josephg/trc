// E0310
#![allow(warnings)]
fn f<T: Copy>(x: T) ->
impl Copy + 'static { x } //~ ERROR
fn main() {}
