// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(x: &'a mut &'b mut u8) -> &'b mut u8 { &mut **x } //~ ERROR
fn main() {}
