pub trait It<'a, T: 'a>: DoubleEndedIterator<Item = &'a T> + ExactSizeIterator<Item = &'a T> { fn cl(&self) -> Box<dyn It<'a, T> + 'a>; }
pub struct Iter<'a, T: 'a> { inner: Box<dyn It<'a, T> + 'a> }
pub trait Digits<'a>: Sized + Iterator<Item = &'a u8> { fn peek(&mut self) -> Option<Self::Item>; }
pub trait Rf<'a> { type Ref: 'a; }
pub struct Ad<M, T: ?Sized>(std::marker::PhantomData<M>, std::marker::PhantomData<T>);
impl<'a, M, T: ?Sized + 'a> Rf<'a> for Ad<M, T> { type Ref = &'a T; }
pub enum Dom<'a, M, T> where Ad<M, [T]>: Rf<'a> { A { body: <Ad<M, [T]> as Rf<'a>>::Ref }, B(&'a u8, std::marker::PhantomData<M>) }
pub trait Follow<'b> { type Inner; unsafe fn follow(b: &'b [u8], l: usize) -> Self::Inner; }
pub struct Fi; pub struct Sk<T>(std::marker::PhantomData<T>);
impl<'b> Follow<'b> for Fi { type Inner = &'b [u8]; unsafe fn follow(b: &'b [u8], _: usize) -> Self::Inner { b } }
impl<'b, T: Follow<'b> + 'b> Follow<'b> for Sk<T> { type Inner = T::Inner; unsafe fn follow(b: &'b [u8], l: usize) -> Self::Inner { T::follow(b, l) } }
pub trait Rep { type Iter; fn rep(self) -> Self::Iter; }
impl<'a, T> Rep for &'a Vec<T> { type Iter = std::slice::Iter<'a, T>; fn rep(self) -> Self::Iter { self.iter() } }
fn a<'a, T>(s: &mut Iter<'a, T>) -> Option<&'a T> { s.inner.next() }
fn c<'a, I: Digits<'a>>(i: &mut I) -> Option<&'a u8> { i.peek() }
fn e<'a, I: Digits<'a>>(i: &mut I) -> bool { i.peek().is_none() }
fn f<'a, M, T>(d: Dom<'a, M, T>) -> Option<&'a [T]> { match d { Dom::A { body } => Some(body), _ => None } }
fn h(d: &[u8]) -> bool { let g = unsafe { <Sk<Sk<Fi>>>::follow(d, 0) }; g.len() == 1 }
fn i<'a>(d: &'a [u8]) -> &'a [u8] { unsafe { <Sk<Sk<Fi>>>::follow(d, 0) } }
fn k<'a>(v: &'a Vec<String>) -> Option<&'a String> { v.rep().next() }
fn m(v: &Vec<String>) -> usize { let mut n = 0; for x in v.rep() { n += x.len(); } n }
fn main() {}
