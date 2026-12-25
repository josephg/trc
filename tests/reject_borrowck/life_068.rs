// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a [String], y: &'b u8) -> &'b str { for x in v.iter() { return x; } "" } //~ ERROR
fn main() {}
