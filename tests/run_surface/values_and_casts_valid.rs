use std::borrow::Cow; use std::fmt::Debug; use std::iter::{empty, once}; use std::io::IoSlice; use std::collections::HashMap; use std::hash::Hash;
#[derive(Clone)] pub struct Av; type Ts = [u8];
pub fn op<'t, T: Clone>(n: &'t Ts, f: impl Fn(T) -> Av, v: &'t Option<T>) -> impl Iterator<Item = (&'t Ts, Av)> { v.as_ref().map(move |v| (n, f(v.clone()))).into_iter() }
pub fn re<'s, T: Clone>(n: &'s Ts, f: impl Fn(T) -> Av, v: &'s T) -> impl Iterator<Item = (&'s Ts, Av)> { once((n, f((*v).clone()))) }
pub const fn ex<'s, T: Iterator<Item = (&'s Ts, Av)>>(v: T) -> T { v }
#[repr(C)] pub struct Mh { i: *mut u8, n: usize } pub struct Is<'a>(&'a [IoSlice<'a>]); pub struct Rm<'a>(Mh, &'a u8);
pub struct Fw<'a>(&'a [u8]); pub struct Op<D>(D, u8); impl<'a> Op<Fw<'a>> { pub fn new(b: &'a [u8]) -> Self { Op(Fw(b), 1) } pub fn nx(&mut self) -> u8 { self.1 } }
pub struct Mo { a: Vec<Ins>, b: Vec<Ins>, c: Option<Ins> } pub struct Ins;
pub trait Vb<'i> { fn nu() -> Self; } pub struct Vd<'de, V, K>(&'de [u8], V, K); pub struct Ds<'de>(&'de [u8]); impl<'de> Ds<'de> { pub fn fs(s: &'de mut [u8]) -> Result<Self, u8> { Ok(Ds(s)) } }
impl<'de, V, K> Vd<'de, V, K> where V: Vb<'de> + From<Vec<V>> + From<HashMap<K, V>> + 'de, K: Hash + Eq + From<&'de str> { pub fn fd(d: Ds<'de>) -> Self { loop {} } pub fn pa(&mut self) -> V { loop {} } }
pub enum Rp2<'a, T> { A(&'a T), B(Cow<'a, str>) } impl<'a, T> Rp2<'a, T> { pub fn ow<'b>(self) -> Rp2<'b, T> where T: Clone { loop {} } } pub enum Rr<'a, T> { E(Vec<Rp2<'a, T>>) }
pub trait Dm { type Kind: ?Sized; } pub trait Kd {} pub struct Le; impl Dm for Le { type Kind = dyn Kd; } pub struct Q<D: Dm + ?Sized>(f64, std::marker::PhantomData<D::Kind>); impl<D: Dm + ?Sized> Clone for Q<D> { fn clone(&self) -> Self { loop {} } } impl<D: Dm + ?Sized> Copy for Q<D> {} pub fn me<D: Dm + ?Sized>(i: impl IntoIterator<Item = Q<D>>) -> Q<D> { loop {} }
pub struct Va(String); pub trait At<'a> { type Output; fn fv(v: Option<&'a Va>) -> Self::Output; } impl<'a> At<'a> for &str { type Output = &'a str; fn fv(v: Option<&'a Va>) -> &'a str { "" } } impl<'a> At<'a> for &Va { type Output = &'a Va; fn fv(v: Option<&'a Va>) -> &'a Va { v.unwrap() } } impl<'a> At<'a> for usize { type Output = usize; fn fv(v: Option<&'a Va>) -> usize { 1 } }
pub trait Fr {} pub trait Fa<'a> { type Output; } impl<'a, A: At<'a>> Fa<'a> for (A,) { type Output = (A::Output,); } impl<'a, A: At<'a>, B: At<'a>> Fa<'a> for (A, B) { type Output = (A::Output, B::Output); }
pub trait Fun<R, A>: 'static { fn inv(&self, a: A) -> R; } impl<F: Fn(A) -> R + 'static, R, A> Fun<R, (A,)> for F { fn inv(&self, a: (A,)) -> R { self(a.0) } } impl<F: Fn(A, B) -> R + 'static, R, A, B> Fun<R, (A, B)> for F { fn inv(&self, a: (A, B)) -> R { self(a.0, a.1) } }
impl Fr for String {} impl Fr for usize {} impl Va { pub fn ff<F, R, A>(f: F) -> Va where F: Fun<R, A> + for<'a> Fun<R, <A as Fa<'a>>::Output>, R: Fr, A: for<'a> Fa<'a> { loop {} } } pub fn lo(v: &Va) -> String { loop {} } pub fn rp(v: &Va, s: &str) -> String { loop {} } pub fn ln(s: &str) -> usize { 1 }
fn a(v: &Option<u8>, w: &u8) { let i = ex(empty().chain(op(b"a", |_: u8| Av, v)).chain(re(b"b", |_: u8| Av, w))); for (n, _) in i { n.len(); } }
fn b<'a>(v: &'a Option<u8>, w: &'a u8) -> impl Iterator<Item = (&'a Ts, Av)> { ex(empty().chain(op(b"a", |_: u8| Av, v)).chain(re(b"b", |_: u8| Av, w))) }
fn c<'a>(r: &Rm<'a>) -> Is<'a> { Is(unsafe { std::slice::from_raw_parts(r.0.i as *const _, r.0.n as _) }) }
fn d(z: &[u8]) -> u8 { const B: [u8; 2] = *b"ab"; let mut s: Option<Op<Fw<'static>>> = None; if z.len() > 1 { s = Some(Op::new(&B)); } match &mut s { Some(s) => s.nx(), None => 0 } }
fn e(m: &Mo) -> impl Iterator<Item = &Ins> { m.a.iter().chain(&m.b).chain(&m.c) }
fn j<'de, V, K>(s: &'de mut [u8]) -> Result<V, u8> where V: Vb<'de> + From<Vec<V>> + From<HashMap<K, V>> + 'de, K: Hash + Eq + From<&'de str> { match Ds::fs(s) { Ok(d) => Ok(Vd::<V, K>::fd(d).pa()), Err(e) => Err(e) } }
fn k<'b, T: Clone>(r: Rr<'_, T>) -> Rr<'b, T> { match r { Rr::E(e) => Rr::E(e.into_iter().map(Rp2::ow).collect()) } }
fn l(i: &String) -> Option<usize> { let mut p = 0; let c = i.as_bytes().get(p..p + "charset".len())?; p += c.len(); Some(p) }
fn m(v: &[Q<Le>]) -> Q<Le> { me(v.iter().copied()) }
fn n(v: &[f64]) -> Q<Le> { me(v.iter().map(|&v| Q(v, std::marker::PhantomData))) }
fn o() { Va::ff(lo); Va::ff(rp); Va::ff(ln); }
fn p(p: &str, v: &HashMap<String, String>, n: usize) -> usize { let x: &str = match v.get(p) { Some(s) => s, None => &p[n..] }; x.len() }
fn main() {}
