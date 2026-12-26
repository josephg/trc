use std::ops::{Deref, DerefMut}; use std::cell::Cell; pub fn ds<T>(_: T) {}
pub trait Tr { fn n(&self) -> impl Iterator<Item = &String>; fn m(&self) -> impl std::future::Future<Output = &String>; } pub struct Ev { t: u8 } pub trait Rg { fn it(&self) -> impl Iterator<Item = &Ev>; }
fn a<T: Tr>(t: T) { let l = t.n().map(|x| x).next(); drop(t); }
fn c<S: Rg>(s: &S) -> bool { s.it().filter(|e| e.t == 1).map(|e| e.t == 2).fold(false, |p, c| p | c) }
fn d<S: Rg>(s: &S) -> Option<&Ev> { s.it().filter(|e| e.t == 1).next() }
fn f() -> impl Deref<Target = impl Deref<Target = impl Sized>> { &&() }
fn g() -> impl Deref<Target = Option<impl Sized>> { &Some(()) }
fn h() -> impl Deref<Target = impl Fn()> { &|| () }
fn i() -> impl Deref<Target = fn(fn(&str) -> usize)> { &((|_| ()) as fn(_)) }
fn k(n: u8) -> impl Sized { if n == 0 { return None; } let x = k(n - 1); drop(x); Some(1) }
fn l<'a>(n: u8, x: &'a str) -> impl Iterator<Item = char> + 'a { let mut v = vec![]; if n > 0 { v.extend(l(n - 1, x)); } v.extend(x.chars()); v.into_iter() }
fn main() {}
