// lifetime
use std::fmt::Debug;
pub trait Cs { fn map(&self, f: &mut dyn FnMut(Option<&u8>, &dyn Debug, Option<&dyn Debug>)); }
pub trait Qd { fn contact(&self, p: &u8, a: &dyn Debug, b: &dyn Debug, n: u8) -> Result<Option<u8>, ()>; }
pub trait Oi { fn it(&self) -> Option<Box<dyn Iterator<Item = u8> + '_>>; }
pub fn obj<T: 'static, F>(_: T, _: F) where F: for<'a> Fn(&'a T) -> Box<dyn Iterator<Item = u8> + Send + 'a> {}
pub fn obj2<T: 'static, F>(_: T, _: F) where F: for<'a> Fn(&'a T) -> Box<dyn Iterator<Item = u8> + 'a> {}
pub struct Lw<I>(pub usize, pub I); impl<I: Iterator> Iterator for Lw<I> { type Item = I::Item; fn next(&mut self) -> Option<I::Item> { self.1.next() } }
pub fn obj3<T: Send + Sync + 'static, F>(_: T, _: F) where F: for<'a> Fn(&'a T) -> Box<dyn Iterator<Item = u8> + Send + Sync + 'a> + Send + Sync + 'static {}
pub trait Oj: Send + Sync { fn it(self: &std::sync::Arc<Self>) -> Option<Box<dyn Iterator<Item = u8> + Send + Sync>> where Self: 'static; }
pub struct Lv<I: Send + Sync>(pub usize, pub I); impl<I: Iterator<Item = u8> + Send + Sync> Iterator for Lv<I> { type Item = u8; fn next(&mut self) -> Option<I::Item> { self.1.next() } }
pub trait Po { fn inv(&self, x: &u8) -> u8; } impl Po for Option<&u8> { fn inv(&self, x: &u8) -> u8 { *x } }
pub struct Rf<'a, S: ?Sized>(pub &'a S);
fn i<T: Oi + 'static>(t: T, n: Vec<u8>) { obj2(t, move |s| Box::new(s.it().unwrap().map(|x| x + n[0]))); } //~ ERROR
fn main() {}
