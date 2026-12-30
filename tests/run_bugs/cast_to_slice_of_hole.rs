use std::ops::Deref; trait Ext<T> { fn ext(&mut self, o: &[T]); } impl<T: Clone> Ext<T> for Vec<T> { fn ext(&mut self, o: &[T]) { self.extend_from_slice(o) } }
trait Ar { type Item; } impl<T, const N: usize> Ar for [T; N] { type Item = T; } struct Sv<A: Ar>(Vec<A::Item>);
impl<A: Ar> Deref for Sv<A> { type Target = [A::Item]; fn deref(&self) -> &[A::Item] { &self.0 } } impl<A: Ar> Ext<A::Item> for Sv<A> where A::Item: Copy { fn ext(&mut self, o: &[A::Item]) { self.0.extend_from_slice(o) } }
impl<A: Ar, B: ?Sized> PartialEq<Sv<A>> for [B; 0] where A::Item: PartialEq<B>, B: Sized { fn eq(&self, _: &Sv<A>) -> bool { true } }
fn init<V: Ext<u8>>(v: &mut V) { v.ext(b"Test!"); }
fn main() { let mut vec = Vec::new(); init(&mut vec); assert_eq!(&vec, b"Test!"); let mut s = Sv::<[u8; 8]>(vec![]); init(&mut s); assert_eq!(&s as &[_], b"Test!"); }
