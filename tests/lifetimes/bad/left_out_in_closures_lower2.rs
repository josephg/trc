#![allow(warnings)]
use std::cell::Cell; pub struct Vb<'t, I>(&'t str, I); pub struct Ar<'a>(Cell<Vec<&'a str>>); fn text<'a>(a: &'a Ar<'a>, s: &'a str) -> &'a str { s }
pub fn a<'a, I>(ar: &'a Ar<'a>, v: &'a [Vb<'a, I>]) -> Vec<&'a str> { let c = |b: &'a Vb<I>| text(ar, b.0); v.iter().map(|b| c(b)).collect() }
pub fn w<'a, 'b, I>(ar: &Cell<&'a str>, v: &'b [Vb<'b, I>]) { let c = |b: &'b Vb<I>| { ar.set(b.0); }; v.iter().for_each(|b| c(b)) }
fn main() {}
