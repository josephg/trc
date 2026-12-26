#![allow(warnings)]
#[derive(Clone, Copy)] pub struct N<T> { pub next: T, pub k: u8 }
pub struct A<T: Copy> { pub l: [T; 2], pub free: T, pub n: [N<T>; 2] }
impl<T: Copy> A<T> { pub fn at(&self, i: usize) -> &T { &self.l[i] } pub fn nd(&self, i: usize) -> &N<T> { &self.n[i] } pub fn md(&mut self, i: usize) -> &mut N<T> { &mut self.n[i] } }
pub struct R<'a, T> { pub r: &'a T, pub o: &'a T }
pub fn eat<T>(t: T) {}
fn a<T: Copy>(s: &mut A<T>) { s.free = *s.at(1); }
fn b<T: Copy>(s: &mut A<T>) { s.free = s.nd(1).next; }
fn c<T: Copy>(s: &mut A<T>) { s.free = s.md(1).next; }
fn d<T: Copy>(s: &mut A<T>) { let x = s.nd(1).next; s.free = x; }
fn e<T: Copy>(s: &mut A<T>) { s.l[0] = *s.at(1); s.l[1] = s.nd(0).next; }
fn f<'a>(s: &mut A<&'a u8>) { s.free = *s.at(1); s.free = s.nd(1).next; }
fn g<T: Copy>(s: &mut A<T>) { let y = s.at(1); s.free = *y; s.free = *s.at(0); }
fn i<T: Copy>(s: &mut A<T>) { s.n[0] = *s.nd(1); }
fn j<T: Copy>(mut v: Vec<T>) { v[0] = *v.last().unwrap(); v[1] = *v.iter().next().unwrap(); }
fn k<T: Clone>(v: &mut Vec<T>, mut w: T) { w = v.last().unwrap().clone(); v[0] = v[1].clone(); v.push(w); }
fn l<T: Copy>(v: &mut Vec<T>, mut w: T) { w = *v.last().unwrap(); v.clear(); eat(w); }
fn m<T: Copy, I: Iterator<Item = T> + Clone>(s: &mut A<T>, i: I) { s.free = i.clone().next().unwrap(); let c = |x: T| x; let r = &c; s.free = r(*s.at(1)); }
fn n<I: Iterator>(v: &mut Vec<I::Item>) where I::Item: Copy { v[0] = *v.last().unwrap(); let r = &v[1]; v[0] = *r; }
fn main() {}
