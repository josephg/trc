// edition: 2024
#![allow(warnings)]
use std::future::Future; fn eat<T>(_: T) {} fn run<F: Future>(_: F) -> F::Output { loop {} } async fn later(x: &String) -> &String { x } fn all(x: &Vec<String>) -> impl Iterator<Item = &String> { x.iter() } trait Tk<'a> { fn t(&self, x: &'a u8); } struct Loud<'a>(&'a String); impl Drop for Loud<'_> { fn drop(&mut self) {} } trait Gt<'a> { fn gt(self) -> &'a u8; } impl<'a> Gt<'a> for &'a u8 { fn gt(self) -> &'a u8 { self } }
use std::borrow::Cow; #[derive(Clone)] enum N<'a> { C(Cow<'a, str>), L(Box<K<'a>>) } #[derive(Clone)] enum K<'a> { E(Cow<'a, [N<'a>]>) } fn n<'a>(x: &'a str) -> N<'a> { loop {} } fn k<'a>(x: &'a [N<'a>]) -> K<'a> { K::E(Cow::Borrowed(x)) } fn f() { let a = vec![n("a"), n("b")]; let b = k(a.as_slice()); eat(b); }
