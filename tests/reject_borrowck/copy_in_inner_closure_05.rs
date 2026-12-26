// lifetime
#![allow(warnings)]
pub fn foo(v: &[u8]) -> usize { 1 } pub fn it<F: Fn() -> G, G: Fn() -> usize>(f: F) {} #[derive(Clone, Copy)] pub struct C(pub u8, pub u8); impl C { pub fn g(&self) -> usize { 1 } }
fn m(v: &[Vec<u8>]) -> usize { let n = 2; v.iter().map(move |a| a.iter().map(|x| x + n)).map(|i| i.count()).sum() } //~ ERROR
fn main() {}
