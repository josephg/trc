pub struct Er; pub type Res<T> = Result<T, Er>; pub struct W<'a>(std::slice::Iter<'a, u8>);
impl<'a> Iterator for W<'a> { type Item = &'a u8; fn next(&mut self) -> Option<Self::Item> { self.0.next() } }
impl<'a> DoubleEndedIterator for W<'a> { fn next_back(&mut self) -> Option<Self::Item> { self.0.next_back() } }
pub trait Sl { type S; } pub trait Up: Sl { fn up(self, i: Self::S) -> Self; } impl<'i> Sl for &'i str { type S = &'i str; } impl Up for &str { fn up(self, i: Self::S) -> Self { i } }
pub struct M<T>(Vec<T>); impl<'a, T> IntoIterator for &'a M<T> { type Item = &'a T; type IntoIter = std::slice::Iter<'a, T>; fn into_iter(self) -> Self::IntoIter { self.0.iter() } }
pub struct It<'a, T>(<&'a M<T> as IntoIterator>::IntoIter); impl<'a, T> It<'a, T> { fn n(&mut self) -> Option<&'a T> { self.0.next() } fn m(&mut self) -> Option<<&'a M<T> as IntoIterator>::Item> { self.0.next() } }
pub struct Pr<'a, 'b> { o: Option<&'a mut Vec<&'b str>> } impl<'a, 'b> Pr<'a, 'b> { fn f(&mut self) { let mut k = |t: &mut Self| t.o = None; k(self); k(self) } }
fn b<'a>(m: &'a M<u8>) -> Option<&'a u8> { It(m.into_iter()).m() }
fn d<'a>(v: &'a [u8]) -> Option<&'a u8> { let r = W(v.iter()).next_back(); r }
fn main() {}
