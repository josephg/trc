#![allow(warnings)]
pub struct Pa<'a, I, O> { m: Box<dyn Fn(&'a [I], usize) -> Result<(O, usize), String> + 'a> }
impl<'a, I, O> Pa<'a, I, O> { fn new<P>(p: P) -> Self where P: Fn(&'a [I], usize) -> Result<(O, usize), String> + 'a { Pa { m: Box::new(p) } }
  pub fn a<U, F>(self, f: F) -> Pa<'a, I, U> where F: Fn(O) -> U + 'a, O: 'a, U: 'a {
    Pa::new(move |i: &'a [I], s: usize| (self.m)(i, s).map(|(r, p)| (f(r), p))) }
  pub fn b<U, E, F>(self, f: F) -> Pa<'a, I, U> where F: Fn(O) -> Result<U, E> + 'a, O: 'a, U: 'a {
    Pa::new(move |i: &'a [I], s: usize| (self.m)(i, s).map(|(r, p)| (f(r).ok().unwrap(), p))) }
  pub fn c<U, E, F>(self, f: F) -> Pa<'a, I, U> where F: Fn(O) -> Result<U, E> + 'a, E: 'a, O: 'a, U: 'a {
    Pa::new(move |i: &'a [I], s: usize| (self.m)(i, s).map(|(r, p)| (f(r).ok().unwrap(), p))) }
}
fn f_of<O, X, F: Fn(O) -> X>(f: F) -> impl Fn(O) { move |o| { f(o); } }
pub fn e<'a, U, E, F>(f: F) -> Box<dyn Fn() + 'a> where F: Fn() -> Result<U, E> + 'a {
    Box::new(move || { f(); }) }
pub fn g<'a, U, F>(f: F) -> Box<dyn Fn() + 'a> where F: Fn() -> U + 'a {
    Box::new(move || { let x: U = f(); }) }
pub trait Rd<'r> {} pub trait De<'a>: Sized + 'a { fn dec<R: Rd<'a>>(r: &mut R) -> Self; } pub struct Pem; impl Rd<'static> for Pem {}
pub fn h<T: for<'a> De<'a>>() -> T { T::dec(&mut Pem) }
fn need<T: 'static>() {}
pub trait DeO: for<'a> De<'a> {}
pub fn i<T: DeO>() -> T { need::<T>(); T::dec(&mut Pem) }
pub trait Val: Clone + 'static { type It<'b>: Iterator<Item = u32> + 'b where Self: 'b; fn kv<'b>(&'b self) -> Self::It<'b>; }
pub trait Dt { type V<'b>: Vl; } pub trait Vl: Clone { fn kv(self) -> Box<dyn Iterator<Item = (Self, Self)>>; }
type Xs<'a, T> = Box<dyn Iterator<Item = T> + 'a>;
fn rec<'a, T: Clone + 'a>(v: T, f: &'a dyn Fn(T) -> Xs<'a, T>) -> Xs<'a, T> { f(v) }
pub fn wrong<'a, U: Fn(), F>(u: U, f: F) -> Box<dyn Fn() + 'a> where F: Fn() + 'a {
    Box::new(move || { u(); f() }) }
fn main() {}
