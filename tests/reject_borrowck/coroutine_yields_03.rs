// E0502
 #![feature(coroutines, coroutine_trait, stmt_expr_attributes)]

 use std::ops::{Coroutine, CoroutineState}; use std::pin::Pin;
 struct It<G>(G); impl<G: Coroutine + Unpin> Iterator for It<G> { type Item = G::Yield; fn next(&mut self) -> Option<G::Yield> { match Pin::new(&mut self.0).resume(()) { CoroutineState::Yielded(y) => Some(y), _ => None } } }
fn g(x: &mut String) -> usize { let mut g = It(#[coroutine] || { yield &*x; }); let y = g.next(); x.clear(); y.map_or(0, |y| y.len()) } //~ ERROR
fn main() {}
