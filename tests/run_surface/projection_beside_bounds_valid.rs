use std::borrow::Cow; use std::ops::*; use std::fmt::Debug; use std::iter::Peekable; use std::sync::LazyLock; use std::cell::RefCell;
struct So<T>(T);
struct Ev<'e>(&'e u8); struct Dl<I>(I); impl<I: Iterator<Item = Result<T, u8>>, T> Iterator for Dl<I> { type Item = Result<T, u8>; fn next(&mut self) -> Option<Self::Item> { self.0.next() } }
struct De<'e, I> where I: IntoIterator<Item = Result<Ev<'e>, u8>> { ev: Peekable<Dl<<I as IntoIterator>::IntoIter>>, }
trait Ds { fn da(self) -> u8; }
impl<'d, 'e, I> Ds for &'d mut De<'e, I> where I: IntoIterator<Item = Result<Ev<'e>, u8>> { fn da(self) -> u8 { match self.ev.next() { Some(Ok(e)) => *e.0, _ => 0 } } }
trait Fe: Copy + Add<Output = Self> + Mul<Output = Self> + for<'a> Add<&'a Self, Output = Self> + for<'a> Mul<&'a Self, Output = Self> {}
trait Cu { type F: Fe; const A: Self::F; }
trait Pc: Cu { fn n() -> u8; }
trait Pr<I> { type Output; type Error; fn parse(&mut self, i: I) -> Result<(I, Self::Output), Self::Error>; }
impl<I, O, E, F: FnMut(I) -> Result<(I, O), E>> Pr<I> for F { type Output = O; type Error = E; fn parse(&mut self, i: I) -> Result<(I, O), E> { self(i) } }
struct Mr<F, G>(F, G); impl<I: Clone, F: Pr<I>, G: FnMut(<F as Pr<I>>::Output) -> Result<O2, E2>, O2, E2> Pr<I> for Mr<F, G> { type Output = O2; type Error = F::Error; fn parse(&mut self, i: I) -> Result<(I, O2), F::Error> { let (i, o) = self.0.parse(i)?; match (self.1)(o) { Ok(x) => Ok((i, x)), _ => loop {} } } }
pub fn mr<I: Clone, O2, E2, F: Pr<I>, G: FnMut(<F as Pr<I>>::Output) -> Result<O2, E2>>(f: F, g: G) -> impl Pr<I, Output = O2, Error = <F as Pr<I>>::Error> { Mr(f, g) }
pub fn tu<'a>(t: &'static str) -> impl Fn(&'a [u8]) -> Result<(&'a [u8], &'a [u8]), u8> { move |i| Ok((i, i)) }
struct Bo<'a> { c: Option<LazyLock<Vec<Cow<'a, str>>>>, m: Option<u8> }
struct En<'a> { o: Option<&'a LazyLock<Bo<'a>>>, s: Option<LazyLock<Bo<'static>>> }
struct Ab<T>(T); struct Vw<A>(A); struct Ow<A>(Vec<A>); trait Dm { type S: Dm; } struct Ar<S, D: Dm>(S, D);
impl<'a, A: Clone + Add<B, Output = A>, B: Clone, D: Dm, E: Dm> Add<&'a Ar<Vw<&'a B>, E>> for Ar<Ow<A>, D> { type Output = Ar<Ow<A>, D>; fn add(self, r: &'a Ar<Vw<&'a B>, E>) -> Self { self } }
impl<'a, 'b, A: Clone + Add<B, Output = A>, B: Clone, D: Dm, E: Dm> Add<&'a Ar<Ow<B>, E>> for &'b Ar<Ow<A>, D> { type Output = Ar<Ow<A>, D>; fn add(self, r: &'a Ar<Ow<B>, E>) -> Ar<Ow<A>, D> { loop {} } }
pub fn sv<'a, A, D: Dm>(x: &'a Ar<Ow<A>, D>) -> std::vec::IntoIter<Ar<Vw<&'a A>, D::S>> { loop {} } pub fn ze<A, D: Dm>() -> Ar<Ow<A>, D> { loop {} }
fn a<C: Cu>(x: C::F) -> Option<C::F> { Some(x).and_then(|x| { let y = x * &x * &x + &(C::A * &x) + &C::A; Some(y) }) }
fn b<C: Cu, K: AsRef<C::F>>(k: K, z: C::F, d: C::F) -> C::F { let i = *k.as_ref(); i * (z + (z * d)) }
fn c<I: AsRef<str>, C>(s: &C) -> String where for<'a> &'a C: IntoIterator<Item = &'a I> { s.into_iter().fold(String::new(), |mut s, i| { s.push_str(i.as_ref()); s }) }
fn d<I, C>(s: &C) -> Vec<&I> where for<'a> &'a C: IntoIterator<Item = &'a I> { s.into_iter().collect() }
fn f(i: &[u8]) -> Result<(&[u8], &str), u8> { let (i, x) = mr(tu("a"), std::str::from_utf8).parse(i)?; Ok((i, x.trim())) }
fn h(e: &En) -> usize { e.o.map_or(0, |o| o.c.as_ref().map_or(0, |c| c.len())) }
fn i<A: Clone + Add<Output = A>, D: Dm>(x: &Ar<Ow<A>, D>) -> Ar<Ow<A>, D::S> { let mut r = ze(); for s in sv(x) { r = r + &s; } r }
fn main() {}
