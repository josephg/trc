#![allow(warnings)]
use std::error::Error; use std::sync::Arc; pub struct E(Vec<E>, Box<dyn Error + Send + Sync>); impl std::fmt::Debug for E { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) } } impl std::fmt::Display for E { fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { Ok(()) } }
impl Error for E { fn source(&self) -> Option<&(dyn Error + 'static)> { match self.0.len() { 0 => Some(self.1.as_ref()), _ => self.0.first().map(|e| e as &dyn Error) } } }
pub fn a(x: &E) -> &(dyn Error + 'static) { let y: &dyn Error = x; y }
pub trait T { fn t(&self) {} } impl T for u8 {} fn st(x: &(dyn T + 'static)) {}
pub fn b(x: &u8) { let c = |t: &dyn T| t.t(); c(x); st(x as &dyn T); let v: Vec<&dyn T> = vec![x]; st(v[0]); let b: Box<dyn T> = Box::new(1u8); st(&*b); }
pub fn wrong(x: &u8) { let c = |t: &dyn T| st(t); c(x) }
fn main() {}
