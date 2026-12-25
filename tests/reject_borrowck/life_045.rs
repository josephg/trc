// E0621
#![allow(warnings)]
struct S<'a>(&'a u8);
impl<'a> S<'a> {
fn new(x: &'a u8) -> Self { S(x) } }
fn f<'b>(x: &u8, y: &'b u8) -> S<'b> { S::new(x) } //~ ERROR
fn main() {}
