// lifetimes
#![allow(warnings)]
pub trait G<T> {
fn get(&self) -> T; }
fn need<X: G<T>, T>() {}
fn f<'a: 'b, 'b, X: G<&'a u8>>() { need::<X, &'b u8>() } //~ ERROR
fn main() {}
