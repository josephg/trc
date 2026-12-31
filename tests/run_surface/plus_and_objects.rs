// edition: 2021
#![allow(warnings)]
use std::fmt::Debug;
type A = Box<dyn Fn() -> &'static dyn Debug>;
type B<'a> = Box<dyn Fn(&u8) -> &(dyn Debug + Send) + Send + 'a>;
fn a(x: impl Fn(&u8) -> &(dyn Debug + Send) + Clone, y: &(dyn Debug + Send), z: Box<dyn Debug + Send + 'static>, w: &Vec<Box<dyn Debug + Send>>) {}
fn b<T>(x: T) where T: Fn() -> &'static mut (dyn Debug) + Clone {}
trait M { fn m(self); fn n(self: Box<Self>); } 
fn c(x: Box<dyn M>, f: Box<dyn FnOnce()>) { x.n(); f(); }
fn d(x: &dyn Iterator<Item = u8>, y: impl Iterator<Item = u8>) {}
struct D<T = u8>(T) where T: ?Sized; trait E<T = Self> {}
fn main() { fn is_send<T>(_: &T) {} let f: A = Box::new(|| &1); is_send(&f); }
