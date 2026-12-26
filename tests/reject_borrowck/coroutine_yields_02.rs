// lifetime
 #![feature(coroutines, coroutine_trait, stmt_expr_attributes)]

 use std::ops::{Coroutine, CoroutineState}; use std::pin::Pin;
 struct It<G>(G); impl<G: Coroutine + Unpin> Iterator for It<G> { type Item = G::Yield; fn next(&mut self) -> Option<G::Yield> { match Pin::new(&mut self.0).resume(()) { CoroutineState::Yielded(y) => Some(y), _ => None } } }
fn e<'a>(x: &'a u8) -> impl Coroutine<Yield = &'a u8, Return = &'static u8> { #[coroutine] move || { yield &1; x } } //~ ERROR
fn main() {}
