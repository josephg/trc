// lifetimes
#![allow(warnings)]
struct S { v: Vec<u8> }
impl S {
fn m<'a>(&'a mut self, i: Vec<usize>) -> Vec<&'a mut u8> { i.into_iter().map(move |i| self.v.get_mut(i).unwrap()).collect() } } //~ ERROR
fn main() {}
