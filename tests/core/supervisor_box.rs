use std::cell::Cell;
use std::ops::{Deref, DerefMut, Neg};
use std::pin::Pin;
extern "C" { fn putchar(c: i32) -> i32; }
fn o(x: i64) { fn d(x: u64) { if x > 9 { d(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } } if x < 0 { unsafe { putchar(45); } } d(x.unsigned_abs()); unsafe { putchar(32); } }
fn nl() { unsafe { putchar(10); } }
struct D(i64);
impl Drop for D { fn drop(&mut self) { o(-self.0); } }
trait Shape { fn area(&self) -> i64; fn grow(&mut self) {} fn take(self: Box<Self>) -> i64; }
struct Sq(i64, D);
struct Un;
impl Shape for Sq { fn area(&self) -> i64 { self.0 * self.0 } fn grow(&mut self) { self.0 += 1; } fn take(self: Box<Self>) -> i64 { let Sq(a, _d) = *self; a } }
impl Shape for Un { fn area(&self) -> i64 { 1 } fn take(self: Box<Self>) -> i64 { 77 } }
enum List { Nil, Cons(i64, Box<List>) }
impl List { fn sum(&self) -> i64 { match self { List::Nil => 0, List::Cons(a, t) => a + t.sum() } } }
struct Tree { k: i64, l: Option<Box<Tree>>, r: Option<Box<Tree>>, _d: D }
impl Tree {
    fn ins(t: &mut Option<Box<Tree>>, k: i64) { match t { None => *t = Some(Box::new(Tree { k, l: None, r: None, _d: D(k) })), Some(n) => Tree::ins(if k < n.k { &mut n.l } else { &mut n.r }, k) } }
    fn walk(t: &Option<Box<Tree>>, f: &mut dyn FnMut(i64)) { if let Some(n) = t { Tree::walk(&n.l, f); f(n.k); Tree::walk(&n.r, f); } }
    fn min(mut t: Option<Box<Tree>>) -> Option<Box<Tree>> { while let Some(ref mut n) = t { if n.l.is_none() { break; } t = n.l.take(); } t }
}
fn shape(i: i64) -> Box<dyn Shape> { if i & 1 == 0 { Box::new(Sq(i, D(i + 50))) } else { Box::new(Un) } }
fn adder(n: i64) -> Box<dyn Fn(i64) -> i64> { Box::new(move |x| x + n) }
fn compose(f: Box<dyn Fn(i64) -> i64>, g: Box<dyn Fn(i64) -> i64>) -> impl Fn(i64) -> i64 { move |x| g(f(x)) }
struct My<T>(Box<T>);
impl<T> Deref for My<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
impl<T> DerefMut for My<T> { fn deref_mut(&mut self) -> &mut T { &mut self.0 } }
struct Loc(i64);
impl Neg for Box<Loc> { type Output = i64; fn neg(self) -> i64 { -self.0 } }
fn early(c: bool) -> i64 { let a = Box::new(D(200)); let b = Box::new(D(201)); if c { drop(a); return 1; } let _m = a; let D(x) = &*b; *x }
fn main() {
    { let a = Box::new(D(1)); let b = a; o(b.0); let c = *b; o(c.0); } nl();
    { let mut l = List::Nil; for i in 0..10 { l = List::Cons(i, Box::new(l)); } o(l.sum()); } nl();
    { let mut t = None; for k in [5, 2, 8, 1, 9, 3] { Tree::ins(&mut t, k); } Tree::walk(&t, &mut |k| o(k)); let m = Tree::min(t); o(m.as_ref().unwrap().k); } nl();
    { let mut s = [shape(2), shape(3), shape(4)]; for x in s.iter_mut() { x.grow(); o(x.area()); } let [a, b, c] = s; o(b.take()); o(a.take()); drop(c); } nl();
    { let f = compose(adder(3), Box::new(|x| x * 2)); o(f(4)); let g: Box<dyn FnOnce() -> D> = { let d = D(60); Box::new(move || d) }; let r = g(); o(r.0); let c = Cell::new(0); { let mut h: Box<dyn FnMut(i64) + '_> = Box::new(|x| c.set(c.get() + x)); h(4); h(5); } o(c.get()); } nl();
    { let mut m = My(Box::new([1i64, 2, 3])); m[1] = 20; o(m.iter().sum()); o(m.len() as i64); o(-Box::new(Loc(8))); } nl();
    { o(early(true)); o(early(false)); } nl();
    { let x: Box<[i64]> = Box::new([4, 5, 6]); o(x.len() as i64); o(x[2]); let y: Box<[D]> = Box::new([D(70), D(71)]); o(y[1].0); let p = Box::into_raw(Box::new(D(72))); unsafe { (*p).0 += 1; drop(Box::from_raw(p)); } let l: &'static mut i64 = Box::leak(Box::new(9)); *l += 1; o(*l); } nl();
    { let mut b = Box::new((D(80), D(81))); b.0 = D(82); let (_p, q) = *b; o(q.0); let mut z = Box::new(D(83)); *z = D(84); let w = std::mem::replace(&mut *z, D(85)); o(w.0); } nl();
    { let r = &*Box::new(D(90)); o(r.0); let v = Box::new(D(91)); let k = match *v { D(n) if n > 100 => 1, D(n) => n }; o(k); let _ = Box::new(D(92)); o(0); let e: Box<()> = Box::new(()); let _: () = *e; } nl();
    { let mut p: Pin<Box<i64>> = Box::pin(5); *p += 1; o(*p); let c = Box::new(7i64).clone(); o((c == Box::new(7)) as i64); o((Box::new(3) < Box::new(4)) as i64); o(*Box::<i64>::default()); o(size_of::<Option<Box<dyn Shape>>>() as i64 / size_of::<usize>() as i64); let n: Box<Box<Box<D>>> = Box::new(Box::new(Box::new(D(93)))); let i: Box<D> = **n; o(i.0); } nl();
    { let big = Box::new([7u64; 5000]); o(big.iter().sum::<u64>() as i64); for i in 0..200000u64 { let b = Box::new([i; 100]); if b[99] != i { o(-1); } } let mut it: Box<dyn Iterator<Item = i64>> = Box::new((0..5).map(|x| x * x)); it.next(); o(it.sum()); } nl();
}
