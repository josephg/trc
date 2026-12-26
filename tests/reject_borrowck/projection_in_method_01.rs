// E0515
pub struct M<T>(Vec<T>); impl<'a, T> IntoIterator for &'a M<T> { type Item = &'a T; type IntoIter = std::slice::Iter<'a, T>; fn into_iter(self) -> Self::IntoIter { self.0.iter() } }
pub struct It<'a, T>(std::slice::Iter<'a, T>); impl<'a, T> It<'a, T> { fn m(&mut self) -> Option<<&'a M<T> as IntoIterator>::Item> { self.0.next() } fn k(&mut self) -> Option<&'a T> { self.0.next() } }
fn a() -> Option<<&'static M<u8> as IntoIterator>::Item> { let m = M(vec![1]); let r = It(m.0.iter()).k(); r } //~ E0515
fn main() {}
