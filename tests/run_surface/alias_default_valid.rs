pub type Lr<T> = Result<T, std::sync::PoisonError<T>>; pub trait Rw<T> { type R<'a> where Self: 'a; fn rd(&self) -> Self::R<'_>; } impl<T> Rw<T> for std::sync::RwLock<T> { type R<'a> = Lr<std::sync::RwLockReadGuard<'a, T>> where Self: 'a; fn rd(&self) -> Self::R<'_> { match self.try_read() { Ok(i) => return Ok(i), Err(std::sync::TryLockError::Poisoned(i)) => return Lr::Err(i), _ => {} } let r = self.read(); r } }
pub struct Ee<I>(I); pub enum Ew<E> { A(E), B } pub type Ir<I, O, E = Ee<I>> = Result<(I, O), Ew<E>>;
pub trait Rf<'a> { type Ref: 'a; } pub struct Co; pub struct Mu; pub struct Ad<M, T: ?Sized>(std::marker::PhantomData<M>, std::marker::PhantomData<T>); impl<'a, T: ?Sized + 'a> Rf<'a> for Ad<Co, T> { type Ref = &'a T; } impl<'a, T: ?Sized + 'a> Rf<'a> for Ad<Mu, T> { type Ref = &'a mut T; } pub type Re<'a, M, T> = <Ad<M, T> as Rf<'a>>::Ref;
pub enum Dom<'a, M, T> where Ad<M, [T]>: Rf<'a> { A { body: Re<'a, M, [T]> }, B(&'a u8) } impl<'a, M, T> Dom<'a, M, T> where Ad<M, [T]>: Rf<'a> { pub fn new(body: Re<'a, M, [T]>) -> Self { Dom::A { body } } }
pub trait Fo<'b> { type In; fn fo(b: &'b [u8]) -> Self::In; } impl<'b> Fo<'b> for u8 { type In = u8; fn fo(b: &'b [u8]) -> u8 { b[0] } } pub struct Vf<'b> { b: &'b [u8] }
pub trait Cl: Sized { type Ba; } pub struct Pr<'p, T>(&'p T); impl<'p, T> std::ops::Deref for Pr<'p, T> { type Target = T; fn deref(&self) -> &T { self.0 } } impl<'p, T: Cl> Pr<'p, T> { pub fn up(&self) -> &Pr<'p, T::Ba> { loop {} } }
pub enum Dn<'a> { Bo(&'a str), #[cfg(all())] Ow(String) }
pub trait Vs<'d>: Sized { type V; fn v<E>(self) -> Result<Self::V, E>; } pub trait De<'d>: Sized { type E; fn co<V: Vs<'d, V = Ct<'d>>>(self, v: V) -> Result<V::V, Self::E> { self.an(v) } fn an<V: Vs<'d>>(self, v: V) -> Result<V::V, Self::E>; } pub struct Ct<'d>(&'d str); pub trait Sd<'d>: Sized { type V; fn de<D: De<'d>>(self, d: D) -> Result<Self::V, D::E>; }
pub struct Cv<'d>(std::marker::PhantomData<&'d ()>); impl<'d> Vs<'d> for Cv<'d> { type V = Ct<'d>; fn v<E>(self) -> Result<Self::V, E> { Ok(Ct("")) } } impl<'d> Sd<'d> for Cv<'d> { type V = Ct<'d>; fn de<D: De<'d>>(self, d: D) -> Result<Self::V, D::E> { d.co(self) } }
pub trait Bs { type Un: Bs; type Al: Bs; } impl Bs for u8 { type Un = u8; type Al = u8; } pub struct Bl<T, O>(std::marker::PhantomData<O>, [T]); pub struct Sp<M, T, O>(std::marker::PhantomData<(M, T, O)>); impl<'a, T, O> From<&'a Bl<T, O>> for Sp<Co, T, O> { fn from(_: &'a Bl<T, O>) -> Self { Sp(std::marker::PhantomData) } }
pub enum Bd<'a, M = Co, T = u8, O = u8> where T: 'a + Bs, O: 'a, Ad<M, Bl<T, O>>: Rf<'a>, Ad<M, Bl<T::Un, O>>: Rf<'a> { En(Re<'a, M, Bl<T, O>>), Rg { h: Re<'a, M, Bl<T, O>>, b: Re<'a, M, Bl<T::Un, O>> } }
impl<'a, M, T, O> Bd<'a, M, T, O> where T: 'a + Bs, O: 'a, Ad<M, Bl<T, O>>: Rf<'a>, Ad<M, Bl<T::Un, O>>: Rf<'a>, Re<'a, M, Bl<T, O>>: Default { pub fn new(b: Re<'a, M, Bl<T, O>>) -> Self where Sp<M, T, O>: From<Re<'a, M, Bl<T, O>>> { let _: Sp<M, T, O> = b.into(); Self::En(Default::default()) } }
impl<'a, T, O> Default for &'a Bl<T, O> { fn default() -> Self { loop {} } }
impl<T: Bs, O> Bl<T, O> { pub fn dm(&self) -> Bd<Co, T, O> { Bd::new(self) } }
fn a(l: &std::sync::RwLock<u8>) -> u8 { match l.rd() { Ok(g) => *g, Err(_) => 0 } }
fn b<'a>(i: &'a [u8]) -> Ir<&'a [u8], u8> { let (a, b) = i.split_at(1); if a.is_empty() { Err(Ew::A(Ee(i))) } else { Ok((b, a[0])) } }
fn d<T>(s: &[T]) -> Dom<Co, T> { Dom::new(s) }
fn e<T>(s: &mut [T]) -> Dom<Mu, T> { Dom::new(s) }
fn g<'b, K: Fo<'b>, U>(v: Vf<'b>, u: U) -> bool where U: (FnOnce(<K as Fo<'b>>::In, &mut Vf, usize) -> bool) { let mut v = v; let k = K::fo(v.b); u(k, &mut v, 1) }
fn h<'a, T: Cl>(p: &'a Pr<'_, T>) -> &'a T::Ba { p.up() }
fn i<'a>(d: &'a Dn<'_>) -> &'a str { let s = match d { Dn::Bo(s) => s, Dn::Ow(s) => s.as_str() }; s }
fn j<'a>(a: &'a [Option<&'a u8>], c: bool) -> &'a [Option<&'a u8>] { let r = if c { &[] } else { let (_, r) = a.split_at(1); r }; r }
fn l<'a, T: Bs, O>(b: &'a Bl<T, O>) -> Bd<'a, Co, T, O> { Bd::new(b) }
fn n<'a, T: Cl>(p: &'a Pr<'_, T::Ba>) -> &'a T::Ba { p }
fn o<'a, T>(p: &'a Pr<'_, T>) -> &'a T { p }
fn p<'a>(n: u8, d: &'a [&'a str]) -> &'a str { let s = match d { [s, _] => s, [s] => *s, _ => "" }; s }
fn main() {}
