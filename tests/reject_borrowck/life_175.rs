// lifetimes
#![allow(warnings)]
pub trait T<'a> {
fn g(&self) -> &'a u8;
fn d(&'a self) -> &'a u8 { self.g() }
fn e(&self) -> &'a u8 { self.d() } } //~ ERROR
fn main() {}
