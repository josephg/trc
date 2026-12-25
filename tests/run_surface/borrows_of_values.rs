// `&(x + 1)` borrows no `x`, and what is behind a `&` that an own `Deref` gives needs only that `&`.
#![allow(warnings)]
fn three(_: &mut usize, _: &mut usize, _: &mut usize) {}
fn s1(a: &mut usize) { let tmp = *a; three(&mut (tmp - 1), a, &mut (tmp + 1)); }
fn s2(mut a: usize) { let mut f = |a: &mut usize| { let tmp = *a; three(&mut (tmp - 1), a, &mut (tmp + 1)); }; f(&mut a); }
fn s3(mut a: usize, mut b: usize, mut c: usize) {
    let mut n = 0;
    let mut g = |a: &mut usize, b: &mut usize| { std::mem::swap(a, b); n += 1; };
    let mut h = |a: &mut usize, b: &mut usize, c: &mut usize| { g(a, b); g(b, c); g(a, b); };
    if a > 5 { let mut f = |a: &mut usize| { let tmp = *a; h(&mut (tmp - 1), a, &mut (tmp + 1)); }; f(&mut a); f(&mut b); f(&mut c); }
    h(&mut a, &mut b, &mut c);
}
fn main() {}
use std::pin::Pin;
fn u1(mut a: Pin<&mut &[u8]>, n: usize) { *a = &a[n..]; }
fn u2(mut a: Box<&[u8]>, n: usize) { *a = &a[n..]; }
fn u3(mut a: std::cell::RefMut<'_, &[u8]>, n: usize) { *a = &a[n..]; }
fn u4(mut a: std::cell::RefMut<'_, &str>, n: usize) { *a = a.trim(); let x: &str = *a; *a = "b"; drop(x); }
struct S { next: u32, prev: u32 }
struct L { slots: Box<[S]>, v: Vec<S>, r: Box<Vec<S>> }
impl L {
    fn x1(&mut self, i: usize) { self.slots[self.slots[i].next as usize].prev = self.slots[i].prev; }
    fn x3(&mut self, i: usize) { self.r[0].prev = 1; let a = &self.r[1..]; let b = a.len(); self.r[b].next = 2; }
}
