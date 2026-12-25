// lifetimes
#![allow(warnings)]
pub trait T<'a> {
fn g(&'a self);
fn e(&self) where Self: 'a { self.g() } } //~ ERROR
fn main() {}
