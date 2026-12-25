// lifetimes
#![allow(warnings)]
struct I<'a, T>(&'a mut [T]);
impl<'a, T> Iterator for I<'a, T> { type Item = &'a mut T;
fn next(&mut self) -> Option<&'a mut T> { Some(&mut self.0[0]) } } //~ ERROR
fn main() {}
