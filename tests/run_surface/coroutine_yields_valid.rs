 #![feature(coroutines, coroutine_trait, stmt_expr_attributes)]

 use std::ops::{Coroutine, CoroutineState}; use std::pin::Pin;
 struct It<G>(G); impl<G: Coroutine + Unpin> Iterator for It<G> { type Item = G::Yield; fn next(&mut self) -> Option<G::Yield> { match Pin::new(&mut self.0).resume(()) { CoroutineState::Yielded(y) => Some(y), _ => None } } }
fn a() {}
fn b<'a>(x: &'a u8) -> impl Iterator<Item = &'a u8> { It(#[coroutine] move || { yield x; }) }
fn d<'a>(x: &'a u8) -> impl Coroutine<Yield = &'static u8, Return = &'a u8> { #[coroutine] move || { yield &1; x } }
fn f(x: &mut String) -> usize { let mut g = It(#[coroutine] || { yield &*x; }); let y = g.next(); let n = y.map_or(0, |y| y.len()); drop(g); x.clear(); n }
fn main() {}
