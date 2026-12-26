// E0597
pub struct M<T>(Vec<T>); impl<'a, T> IntoIterator for &'a M<T> { type Item = &'a T; type IntoIter = std::slice::Iter<'a, T>; fn into_iter(self) -> Self::IntoIter { self.0.iter() } }
pub fn f1<'a, T>(x: &'a M<T>) -> <&'a M<T> as IntoIterator>::Item { &x.0[0] } pub fn f2<'a, T>(x: &'a M<T>) -> Option<<&'a M<T> as IntoIterator>::Item> { x.0.get(0) } pub fn f3<'a>(x: &'a M<u8>) -> <&'a M<u8> as IntoIterator>::Item { &x.0[0] }
pub struct J<'a, T>(&'a M<T>); impl<'a, T> J<'a, T> { fn m(&self) -> <&'a M<T> as IntoIterator>::Item { &self.0.0[0] } }
pub async fn g1<T, F: AsyncFn(T) -> R, R>(t: T, f: F) -> R { f(t).await }
async fn f() -> &'static str { let s = String::from("a"); let r = g1(&*s, async |x: &'static str| x).await; r } //~ E0597
fn main() {}
