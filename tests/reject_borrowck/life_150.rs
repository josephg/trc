// lifetimes
#![allow(warnings)]
struct C<'a>(&'a u8);
fn f<'a>(c: C<'a>) { let _: C<'static> = c; } //~ ERROR
fn main() {}
