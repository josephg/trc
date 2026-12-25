// lifetimes
#![allow(warnings)]
pub trait R { type O; } pub struct F<T: R, O = <T as R>::O>(T, Option<O>); pub struct W<O, S = u8>(Option<O>, S);
impl<T: R> F<T> {
fn g<'a>(&self, w: &'a W<T::O>) -> &'a F<T> { self.me() } //~ ERROR
fn me(&self) -> &Self { self } }
fn main() {}
