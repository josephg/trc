#![feature(min_specialization, rustc_attrs)]
#![allow(internal_features)]
// What `min_specialization` allows.
trait X { fn f(&self) -> u32; }
impl<T> X for T { default fn f(&self) -> u32 { 1 } }
impl X for u8 { fn f(&self) -> u32 { 2 } }
impl<'a> X for &'a str { fn f(&self) -> u32 { 3 } }
impl<A, B> X for (A, B) { fn f(&self) -> u32 { 4 } }
#[rustc_specialization_trait] trait Always { fn n(&self) -> u32; }
impl Always for u16 { fn n(&self) -> u32 { 50 } }
impl<T> Always for [T; 2] { fn n(&self) -> u32 { 51 } }
impl<T: Always> X for T { default fn f(&self) -> u32 { self.n() } }
struct Sorted<T: PartialOrd>(T, T);
impl<T: PartialOrd> X for Sorted<T> { fn f(&self) -> u32 { if self.0 < self.1 { 6 } else { 7 } } }
#[unsafe(rustc_allow_lifetime_dependent_specialization)] trait Fused {}
trait Y { fn y(&self) -> u32; }
impl<T: Clone> Y for T { default fn y(&self) -> u32 { 8 } }
impl<T: Clone + Fused> Y for T { fn y(&self) -> u32 { 9 } }
#[derive(Clone)] struct F; impl Fused for F {}
trait Get { type I; fn get(&self) -> Self::I; }
struct G<T>(T); impl<T> Get for G<T> { type I = T; fn get(&self) -> T { unsafe { std::ptr::read(&self.0) } } }
trait Ext<T> { fn e(self) -> u32; }
impl<T, I: Get<I = T>> Ext<T> for I { default fn e(self) -> u32 { 10 } }
impl<T> Ext<T> for G<T> { fn e(self) -> u32 { 11 } }
struct H(u8); impl Get for H { type I = u8; fn get(&self) -> u8 { self.0 } }
fn all<T>(x: T) -> u32 { x.f() }
// Heads that are well formed though a parameter is `?Sized`: behind a pointer, at the end, or said to be `Sized` elsewhere.
struct P<X>(X); struct Q<X: ?Sized>(u8, X);
trait N { fn n(&self) -> u32; }
impl<X: ?Sized> N for P<X> where X: Sized { fn n(&self) -> u32 { std::mem::size_of::<X>() as u32 } }
impl<X: ?Sized> N for Q<X> { fn n(&self) -> u32 { std::mem::size_of_val(&self.1) as u32 } }
impl<X: ?Sized> N for (P<&X>, u8) { fn n(&self) -> u32 { std::mem::size_of_val(self.0.0) as u32 } }
fn size<X: ?Sized>(_: &X) -> usize where X: Sized { std::mem::size_of::<X>() }

fn main() {
    let q: &Q<[u16]> = &Q(1, [1u16, 2, 3]);
    assert!((P(1u16).n(), q.n(), (P("abcde"), 1u8).n(), size(&1u32)) == (2, 6, 5, 4));
    let s = String0([1]);
    assert!((all(1i32), all(2u8), all(&*"a"), all((1, 2)), all(3u16), all([1, 2]), all(s)) == (1, 2, 3, 4, 50, 51, 1));
    assert!((all(Sorted(1, 2)), all(Sorted(2, 1)), 1u8.y(), F.y(), G(1u8).e(), H(1).e()) == (6, 7, 8, 9, 11, 10));
}
struct String0([u8; 1]);
