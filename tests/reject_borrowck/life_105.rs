// lifetimes
#![allow(warnings)]
fn f<'a, 'b: 'a>(x: &'a mut &'b mut str) -> &'b mut str { x } //~ ERROR
fn main() {}
