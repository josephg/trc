// edition: 2024
#![allow(warnings)]
use std::future::Future; fn eat<T>(_: T) {} fn run<F: Future>(_: F) -> F::Output { loop {} } async fn later(x: &String) -> &String { x } fn all(x: &Vec<String>) -> impl Iterator<Item = &String> { x.iter() } trait Tk<'a> { fn t(&self, x: &'a u8); } struct Loud<'a>(&'a String); impl Drop for Loud<'_> { fn drop(&mut self) {} } trait Gt<'a> { fn gt(self) -> &'a u8; } impl<'a> Gt<'a> for &'a u8 { fn gt(self) -> &'a u8 { self } }
fn f() { let mut w = String::new(); let l = Box::pin(later(&w)) as std::pin::Pin<Box<dyn Future<Output = _> + '_>>; w.push('a'); eat(l); }
