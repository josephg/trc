// lifetimes
#![allow(warnings)]
struct S { v: Vec<u8> }
impl S {
fn g(&self) -> &Vec<u8> { &self.v }
fn h<'x>(&self, y: &'x S) -> &'x Vec<u8> { self.g() } } //~ ERROR
fn main() {}
