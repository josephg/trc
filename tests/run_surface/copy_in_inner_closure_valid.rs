#![allow(warnings)]
pub fn foo(v: &[u8]) -> usize { 1 } pub fn it<F: Fn() -> G, G: Fn() -> usize>(f: F) {} #[derive(Clone, Copy)] pub struct C(pub u8, pub u8); impl C { pub fn g(&self) -> usize { 1 } }
fn a(v: &[u8]) { let c = move || || foo(v); }
fn b(v: &[u8]) { let c = move || || v.len(); }
fn c(v: &[u8]) { let c = || || foo(v); c()(); }
fn e(n: usize) { let c = move || move || n; it(c); }
fn g(k: &C) { let c = move || || k.g(); it(c); }
fn h(k: &C) { let c = move || || k.1 as usize; it(c); }
fn j(k: C) { let c = |q: C| move || k.0 + q.0; c(k)(); }
fn l(v: &[Vec<u8>]) -> usize { let n = 2; v.iter().map(move |a| a.iter().map(move |x| x + n)).map(|i| i.count()).sum() }
fn n(v: &[Vec<u8>], w: &Vec<u8>) -> usize { v.iter().flat_map(move |a| a.iter().filter(|x| w.contains(x))).count() }
fn o(v: Vec<Vec<u8>>, w: Vec<u8>) -> usize { v.iter().flat_map(|a| a.iter().filter(|x| w.contains(x))).count() }
fn p(w: Vec<u8>) { let mut c = move || { let mut n = 0; w.iter().for_each(|x| n += *x); n }; c(); c(); }
fn r(w: &Vec<u8>) { let c = move || async { foo(w) }; }
fn s(w: &Vec<u8>) { let c = move || async { w.len() }; }
fn t(w: Vec<u8>) { let f = move || { let g = || w.len(); let h = || g() + 1; h() }; f(); f(); }
fn main() {}
