// lifetimes
#![allow(warnings)]
pub struct S<T>(T);
impl<T> S<T> {
fn m<U>(&self, u: U) -> U { u } }
fn f<'a, 'b>(s: S<&'a u32>, x: &'b u32) { s.m::<&'a u32>(x); } //~ ERROR
fn main() {}
