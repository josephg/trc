pub struct Re; pub type Nt<S> = Result<<S as St>::Tr, Re>; pub trait St { type Tr; type Va; fn nt(&self, r: &mut u8) -> Nt<Self> where Self: Sized; }
pub trait Wr { type W<S: Tb>; fn cs(self) -> Self::W<u8>; } pub trait Tb {} impl Tb for u8 {} pub struct Rc0(u8); pub struct Cr<S: Tb>(Rc0, std::marker::PhantomData<S>); pub fn fr<S: Tb>(r: &Rc0) -> &Cr<S> { unsafe { &*(r as *const Rc0 as *const Cr<S>) } }
pub struct De<'e, I> where I: IntoIterator<Item = Result<Ev<'e>, Re>> { pub ev: std::iter::Peekable<Dl<<I as IntoIterator>::IntoIter>>, pub o: u8 } pub enum Ev<'e> { S(&'e str), N } pub struct Dl<I> { pub i: I } impl<'e, I: Iterator<Item = Result<Ev<'e>, Re>>> Iterator for Dl<I> { type Item = Result<Ev<'e>, Re>; fn next(&mut self) -> Option<Self::Item> { self.i.next() } }
pub trait Vi<'de> { type V; fn vi(self) -> Self::V; } pub trait Dz<'de>: Sized { type E; fn da<V: Vi<'de>>(self, v: V) -> Result<V::V, Self::E>; }
pub struct Mf<D> { pub d: D } pub trait Fd<'a, T> { fn ne(t: &'a T) -> Self; } pub struct Fw<'a>(&'a u8); impl<'a> Fd<'a, u8> for Fw<'a> { fn ne(t: &'a u8) -> Self { Fw(t) } }
pub struct Om<D> { pub i: Mf<D>, pub g: Option<u8> } impl<'a, D: Fd<'a, u8>> Mf<D> { pub fn new(x: &'a u8) -> Self { Mf { d: D::ne(x) } } } impl<'a, D: Fd<'a, u8>> Om<D> { pub fn em() -> Self { Om { i: Mf::new(&0), g: None } } pub fn at(&mut self, x: &'a u8) -> &mut Self { self.g = Some(*x); self } }
pub trait Ci<'n>: Sized { type C; fn ci(&self, a: &'n u8) -> Self::C; } pub struct Bv<'a, T>(pub Vec<T>, pub &'a u8); impl<'n, T, C> Ci<'n> for Bv<'_, T> where T: Ci<'n, C = C>, C: 'n { type C = Bv<'n, C>; fn ci(&self, a: &'n u8) -> Self::C { Bv(self.0.iter().map(|x| x.ci(a)).collect(), a) } } impl<'n> Ci<'n> for u8 { type C = u8; fn ci(&self, _: &'n u8) -> u8 { *self } }
pub struct Al<'a>(pub Bv<'a, u8>); impl<'n> Ci<'n> for Al<'_> { type C = Al<'n>; fn ci(&self, a: &'n u8) -> Self::C { Al(Ci::ci(&self.0, a)) } }
pub trait Bo<T: ?Sized> { type R<'t>: Rf<T> where Self: 't; fn bs(t: &Self) -> Self::R<'_>; } pub trait Rf<T: ?Sized> { fn cast<'a>(self) -> &'a T where Self: 'a; } impl<T: ?Sized> Rf<T> for &T { fn cast<'a>(self) -> &'a T where Self: 'a { self } } pub trait Bs<'i, 'o, T: ?Sized>: Bo<T> { fn bs(&'i self) -> &'o T; }
pub trait Lt<T> { type Ta: AsRef<[T]> + ?Sized; } pub trait Lu<I, T>: Lt<T> { fn lu(t: &Self::Ta, i: I) -> &T; }
pub trait Df { type F<'a> where Self: 'a; type E; fn af(&self) -> Result<Option<Self::F<'_>>, Self::E>; }
fn a() {} impl<'a, S: St + ?Sized> St for &'a S { type Tr = S::Tr; type Va = S::Va; fn nt(&self, r: &mut u8) -> Nt<Self> { let _ = r; Err(Re) } }
fn b() {} impl<S: St> St for Box<S> { type Tr = S::Tr; type Va = S::Va; fn nt(&self, r: &mut u8) -> Nt<Self> { (**self).nt(r) } }
fn f() {} impl<'de, 'e, I> Dz<'de> for &mut De<'e, I> where I: IntoIterator<Item = Result<Ev<'e>, Re>> { type E = Re; fn da<V: Vi<'de>>(self, v: V) -> Result<V::V, Re> { match self.ev.next() { Some(Ok(Ev::S(x))) => { drop(x); Ok(v.vi()) } _ => Err(Re) } } }
fn g<'e, I>(d: &mut De<'e, I>) -> Option<&'e str> where I: IntoIterator<Item = Result<Ev<'e>, Re>> { match d.ev.next() { Some(Ok(Ev::S(x))) => Some(x), _ => None } }
fn i(b: &u8) { let mut s: Option<Om<Fw<'static>>> = None; if *b > 1 { s = Some(Om::em()); } s.get_or_insert_with(Om::em).at(&3); }
fn k<'n>(x: &Bv<'_, Al<'_>>, a: &'n u8) -> Bv<'n, Al<'n>> { Ci::ci(x, a) }
fn m() {} impl<'i, 'o, T: ?Sized, B: Bo<T> + ?Sized + 'i> Bs<'i, 'o, T> for B where B::R<'i>: 'o { fn bs(&'i self) -> &'o T { (B::bs(self) as B::R<'i>).cast() } }
fn o() {} impl<'a, T, V> Lt<V> for &'a T where T: Lt<V>, T::Ta: 'a { type Ta = &'a T::Ta; } impl<'a, T, I, V> Lu<I, V> for &'a T where T: Lu<I, V>, T::Ta: 'a { fn lu(t: &Self::Ta, i: I) -> &V { T::lu(t, i) } }
fn p() {} impl<X: Df + ?Sized> Df for &X { type F<'a> = X::F<'a> where Self: 'a; type E = X::E; fn af(&self) -> Result<Option<Self::F<'_>>, Self::E> { <X>::af(self) } }
fn q() {} impl<X: Df + ?Sized> Df for &mut X { type F<'a> = X::F<'a> where Self: 'a; type E = X::E; fn af(&self) -> Result<Option<Self::F<'_>>, Self::E> { <X>::af(self) } }
fn r<'a, X: Df>(x: &'a &X) -> Result<Option<X::F<'a>>, X::E> { x.af() }
fn main() {}
