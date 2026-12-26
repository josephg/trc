use std::fmt::*;
pub trait Vis<'de> { type Value; } pub struct Cn<'de>(&'de u8); pub trait Dz<'de>: Sized { type Error; fn a<V: Vis<'de>>(self, v: V) -> std::result::Result<V::Value, Self::Error> where V: Vis<'de, Value = Cn<'de>>; }
pub struct Cd<'de, E>(Cn<'de>, E); pub struct Fl<'a, 'de, E>(&'a mut Vec<Cn<'de>>, E);
pub struct Li<T>(T); pub trait Tk { type Out; type Back<'a> where Self: 'a; fn go(self) -> Self::Out; }
impl<'de, E> Dz<'de> for Cd<'de, E> { type Error = E; fn a<V>(self, v: V) -> std::result::Result<V::Value, Self::Error> where V: Vis<'de, Value = Cn<'de>> { Ok(self.0) } } fn a() {}
fn b<T>(l: &Li<T>, f: &mut Formatter) -> std::result::Result<(), std::fmt::Error> where for<'a> &'a T: IntoIterator, for<'a> <&'a T as IntoIterator>::Item: Display { f.debug_list().entries((&l.0).into_iter().map(|x| x.to_string())).finish() }
fn c<'x, T>(l: &'x Li<T>) -> Option<<&'x T as IntoIterator>::Item> where for<'a> &'a T: IntoIterator { l.0.into_iter().next() }
fn f<T>(l: &mut Vec<T>) -> usize where for<'a> &'a T: IntoIterator { let i = (&l[0]).into_iter().count(); l.clear(); i }
fn h<T>(l: &T) -> <&T as Tk>::Out where for<'a> &'a T: Tk { l.go() }
fn j() {} pub trait Ap<U> { type R; fn ap(self, u: U) -> Self::R; } impl<'a, T, U> Ap<U> for &'a T where T: Clone { type R = &'a T; fn ap(self, u: U) -> Self::R { self } } impl<'a, T: Clone> Ap<u8> for &'a mut T { type R = Option<&'a mut T>; fn ap(self, u: u8) -> Self::R { Some(self) } }
fn k() {} pub trait Az { type R; fn az(self) -> Self::R; } impl<'a, T: Tk> Az for &'a T where &'a T: Tk { type R = <&'a T as Tk>::Out; fn az(self) -> Self::R { self.go() } }
fn main() {}
