use std::cell::RefCell; use std::fmt::Debug; use std::borrow::Cow; use std::future::Future;
pub trait Ix<S: ?Sized> { type Out: ?Sized; fn get(self, s: &S) -> Option<&Self::Out>; fn at(self, s: &mut S) -> &mut Self::Out; }
impl<T> Ix<[T]> for usize { type Out = T; fn get(self, s: &[T]) -> Option<&Self::Out> { s.get(self) } fn at(self, s: &mut [T]) -> &mut Self::Out { &mut s[self] } }
pub trait St { type Sl: ?Sized; fn sl(&self) -> Option<&Self::Sl>; } impl<'a, K: 'a> St for &'a [K] { type Sl = [K]; fn sl(&self) -> Option<&Self::Sl> { self.get(1..) } }
pub trait Pk { fn pick<'a>(&'a self, s: &'a str) -> impl Iterator<Item = &'a str> + 'a; } fn j<P: Pk>(p: P) -> usize { let s = String::new(); let n = p.pick(&s).count(); n }
pub trait Tw { type E; fn w(&self) -> Result<(), Self::E>; } impl<T: Tw> Tw for &T { type E = T::E; fn w(&self) -> Result<(), Self::E> { (*self).w() } } fn k<'a, T: Tw>(t: &'a T, s: &'a str) -> Result<&'a str, (T::E, &'a str)> { match (&t).w() { Ok(()) => Ok(s), Err(e) => Err((e, s)) } }
fn a<'a, T: Copy + 'a, I: IntoIterator<Item = &'a T>>(i: I, v: &mut Vec<T>) { let mut i = i.into_iter(); while let Some(x) = i.next() { v.push(*x); } }
fn b<'a, K: 'a, V: 'a>(i: impl Iterator<Item = (&'a K, &'a V)>) -> impl Iterator<Item = &'a K> { i.map(|x| x.0) }
fn c(x: &[&str], n: usize) -> usize { let y = &x[..n]; y[0].len() }
fn d<'a>(x: &[(&'a str, &'a [char])]) -> &'a str { x[0].0 }
fn e(x: &mut [&mut [u8]]) { x[0][0] = 1; for y in x.iter_mut() { y[0] = 1; } }
fn f<T: Clone>(w: Cow<T>) -> T { let r = &*w; r.clone() }
async fn g<F: AsyncFn(u8) -> u8>(f: F) -> u8 { f(1).await }
async fn h<F>(f: F) -> u8 where F: AsyncFnMut(&u8) -> u8 { let mut f = f; f(&1).await }
fn i<T: Debug>(x: &RefCell<Vec<T>>) -> usize { let y = x.borrow(); let z = y.as_slice(); z.len() }
fn l<'a>(s: &'a str) -> Result<impl Fn() -> usize + 'a, ()> { Ok(move || s.len()) } fn m(s: &str) -> usize { l(s).unwrap()() }
fn n1<'a>(s: &'a str) -> impl Fn(&'a str) -> &'a str + use<'a> { move |x| if x.len() > 1 { x } else { s } } fn n2(a: &str) -> usize { let f = n1(a); f("x").len() }
fn o1() -> impl Fn(&str) -> &str { |x: &str| -> &str { &x[1..] } } fn o2(a: &str) -> &str { let f = o1(); f(a) }
fn main() {}
