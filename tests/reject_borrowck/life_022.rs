// lifetimes
#![allow(warnings)]
struct S<'a>(&'a u8);
impl<'a> S<'a> {
fn g(&'a self) -> &'a u8 { self.0 }
fn h(&self) -> &'a u8 { self.g() } } //~ ERROR
fn main() {}
