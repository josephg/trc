// lifetime
#![allow(warnings)]
pub fn foo(v: &[u8]) -> usize { 1 } pub fn it<F: Fn() -> G, G: Fn() -> usize>(f: F) {} #[derive(Clone, Copy)] pub struct C(pub u8, pub u8); impl C { pub fn g(&self) -> usize { 1 } }
fn f(k: C) { let c = move || || k.g(); } //~ ERROR
fn main() {}
