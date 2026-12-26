pub trait Cb<T: Fo>: Fn(&T, &T::V) {} impl<T: Fo, F: Fn(&T, &T::V)> Cb<T> for F {} pub trait Fo { type V; } pub fn any<T>() -> T { loop {} } pub struct Br<T: Fo> { pub cb: Box<dyn Cb<T>> } pub trait Hd: Fn(&str) -> &str {} impl<F: Fn(&str) -> &str> Hd for F {}
pub trait Yk<'a> { type O: 'a; fn gi(&self) -> Self::O; } pub struct My; impl<'a> Yk<'a> for My { type O = &'a usize; fn gi(&self) -> &'a usize { &3 } } pub struct Fr; impl<'a> Yk<'a> for Fr { type O = &'a String; fn gi(&self) -> &'a String { loop {} } } pub fn me<T, F>(t: T, f: F) where T: for<'n> Yk<'n>, F: for<'m> Fn(<T as Yk<'m>>::O) { let v = t.gi(); f(v); } pub fn wu<T, F>(f: F) where T: for<'a> Yk<'a>, F: for<'a> FnOnce(&'a String) -> <T as Yk<'a>>::O {} pub struct Yo<Y: for<'a> Yk<'a>>(std::marker::PhantomData<Y>); impl<Y: for<'a> Yk<'a>> Yo<Y> { pub fn pr<P>(&self, f: for<'a> fn(&<Y as Yk<'a>>::O, &'a ()) -> <P as Yk<'a>>::O) -> Yo<P> where P: for<'a> Yk<'a> { loop {} } } pub fn ru<'x>(s: &String) -> &'static String { loop {} }
pub trait Dt<T>: FnOnce(&T) -> Self::Fo { type Fo; } impl<T, R, F: FnOnce(&T) -> R> Dt<T> for F { type Fo = R; } pub trait Tg<'a, 'b, 'c> {} pub trait Db<'a, 'b>: for<'c> Tg<'a, 'b, 'c> {} pub fn nt<T: for<'a, 'b, 'c> Tg<'a, 'b, 'c>>() {} pub trait Ga { type I<'a> where Self: 'a; fn nx<'a>(&'a mut self) -> Option<Self::I<'a>>; } pub struct En<I>(I, usize); pub trait Mi { type A; } impl<T> Mi for T { type A = T; } pub fn is<T: 'static>() {}
use std::cell::Cell; pub trait Th {} impl Th for u8 {}
fn a<T: Fo>(b: &Br<T>) { (b.cb)(any(), any()); (b.cb)(&any(), &any()) }
fn b(h: &dyn Hd) -> usize { let s = String::new(); h(&s).len() }
fn d(h: impl Hd) -> usize { let s = String::new(); h(&s).len() }
fn f() { me(My, |x| println!("{x:?}")); }
fn h() { wu::<Fr, _>(|f| f); wu::<Fr, _>(|f| -> &String { f }); }
fn j(y: Yo<Fr>) -> Yo<My> { y.pr(move |k, _| &3) }
fn k(y: Yo<Fr>) -> Yo<Fr> { y.pr(move |k, _| *k) }
fn l(y: Yo<Fr>) -> Yo<Fr> { y.pr(move |k, _| ru(k)) }
fn m<T, D: Dt<T>>(v: T, f: D) -> (T, D::Fo) { let o = f(&v); (v, o) }
fn n<T: for<'a, 'b> Db<'a, 'b>>() { nt::<T>() }
fn o<T>() where <T as Mi>::A: 'static { is::<T>() }
fn p<'a>(x: Cell<&'a u8>) -> Cell<&'a (dyn Th + 'static)> { x }
fn r<'a: 'b, 'b>(x: Cell<&'a u8>) -> Cell<&'b dyn Th> { x }
fn main() {}
