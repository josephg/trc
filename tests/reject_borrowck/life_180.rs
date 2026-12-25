// lifetimes
#![allow(warnings)]
pub trait G<'a, T> {
fn get(&self) -> &'a T; }
fn f<'a, 'b, X: G<'a, u8>>(x: X, b: &'b u8) -> &'b u8 { x.get() } //~ ERROR
fn main() {}
