// lifetimes
#![allow(warnings)]
fn f<'a, 'b>(v: &'a Vec<&'b u8>) -> &'b &'b u8 { for x in v { return x; } loop {} } //~ ERROR
fn main() {}
