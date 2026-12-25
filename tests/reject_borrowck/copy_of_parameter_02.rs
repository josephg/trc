// E0506
#![allow(warnings)]
#[derive(Clone, Copy)] pub struct N<T> { pub next: T, pub k: u8 }
pub struct A<T: Copy> { pub l: [T; 2], pub free: T, pub n: [N<T>; 2] }
impl<T: Copy> A<T> { pub fn at(&self, i: usize) -> &T { &self.l[i] } pub fn nd(&self, i: usize) -> &N<T> { &self.n[i] } pub fn md(&mut self, i: usize) -> &mut N<T> { &mut self.n[i] } }
pub struct R<'a, T> { pub r: &'a T, pub o: &'a T }
pub fn eat<T>(t: T) {}
fn o() { let mut x = 1; let y = 2; let c = || y + x; let mut d = c; let r = &c; d = *r; x = 2; d(); } //~ ERROR
fn main() {}
