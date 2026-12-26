pub trait St<'a> { type Item: 'a; fn nx(&'a mut self) -> Option<Self::Item>; } pub trait Is<'a> { type Item: 'a; type Into: St<'a, Item = Self::Item>; fn is(self) -> Self::Into; } impl<'a, S: St<'a>> Is<'a> for S { type Item = S::Item; type Into = S; fn is(self) -> S { self } }
#[derive(Clone, Copy)] pub struct Ou(u64); pub struct So<S>(S); impl<'a, S> St<'a> for So<S> where S: St<'a, Item = (&'a [u8], u64)> { type Item = (&'a [u8], Ou); fn nx(&'a mut self) -> Option<Self::Item> { self.0.nx().map(|(k, v)| (k, Ou(v))) } }
pub struct Bu(Vec<u8>); impl Bu { pub fn es<'f, I, S>(&mut self, i: I) -> Option<()> where I: for<'a> Is<'a, Into = S, Item = (&'a [u8], Ou)>, S: 'f + for<'a> St<'a, Item = (&'a [u8], Ou)> { let mut s = i.is(); while let Some((k, _)) = s.nx() { self.0.extend(k); } None } }
#[derive(Clone)] pub struct Na(u8); pub trait Wf<T> { fn wf(t: T) -> Self; } pub trait Di<T> { fn di(&self, b: &T) -> Vec<T>; } pub trait Pu: Copy { const M: Self; }
pub fn asc<T: for<'a> TryFrom<&'a Na> + Pu + for<'a> Wf<&'a Na>>(x: &Na, b: u64) -> Vec<T> where u64: TryFrom<T>, Na: From<T> { let mut v = vec![]; if let Ok(t) = T::try_from(x) { v.push(t); } v.push(T::wf(x)); v }
fn a<'f, I, S>(b: &mut Bu, i: I) -> Option<()> where I: for<'a> Is<'a, Into = S, Item = (&'a [u8], u64)>, S: 'f + for<'a> St<'a, Item = (&'a [u8], u64)> { b.es(So(i.is())) }
fn b<T: for<'a> TryFrom<&'a Na> + Pu + for<'a> Wf<&'a Na>>(x: &Na, b: &T) -> Vec<T> where u64: TryFrom<T>, Na: From<T> { if let Ok(b) = u64::try_from(*b) { asc(x, b) } else { vec![T::M] } }
fn d<T>(s: &mut So<T>) -> Vec<&[u8]> where T: for<'a> St<'a, Item = (&'a [u8], u64)> { let mut v = vec![]; if let Some((k, _)) = s.nx() { v.push(k); } v }
fn g<I>(b: &mut Bu, i: I) -> Option<()> where I: for<'a> St<'a, Item = (&'a [u8], Ou)> { b.es(i) }
fn main() {}
