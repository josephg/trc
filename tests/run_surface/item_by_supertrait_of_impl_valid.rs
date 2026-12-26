trait Li<I>: Iterator<Item = I> + DoubleEndedIterator + ExactSizeIterator {}
impl<I, T> Li<I> for T where T: Iterator<Item = I> + DoubleEndedIterator + ExactSizeIterator {}
trait Lb<'a, D>: Iterator<Item = D> + DoubleEndedIterator {}
impl<'a, D, T> Lb<'a, D> for T where T: Iterator<Item = D> + DoubleEndedIterator {}
trait En { fn it<D>(d: &[D]) -> impl Li<&D>; fn ib<D>(d: &[D]) -> impl Lb<'_, &D>; fn iw<D>(d: &[D]) -> impl Iterator<Item = &D>; }
struct Le;
impl En for Le { fn it<D>(d: &[D]) -> impl Li<&D> { d.iter() } fn ib<D>(d: &[D]) -> impl Lb<'_, &D> { d.iter() } fn iw<D>(d: &[D]) -> impl Iterator<Item = &D> { d.iter() } }
struct Dv<E>(Vec<u64>, std::marker::PhantomData<E>);
impl<E: En> Dv<E> { fn al(&self) -> impl Lb<'_, &u64> { E::ib(&self.0) } fn am(&self) -> impl Li<&u64> { E::it(&self.0) } }
fn a<E: En>(d: &[u8]) -> usize { E::it(d).rev().position(|d| *d != 0).unwrap_or(1) }
fn b<E: En>(d: &[u8]) -> usize { E::ib(d).rev().position(|d| *d != 0).unwrap_or(1) }
fn c<E: En>(d: &[u8]) -> Option<&u8> { let mut i = E::ib(d); i.next() }
fn e<E: En>(d: &Dv<E>) -> Option<&u64> { d.al().take(1).next() }
fn h(d: &[u8]) -> Option<&u8> { let mut i = Le::ib(d); i.next() }
fn j<E: En>(d: &[u8]) -> Option<&u8> { let mut i = E::iw(d); i.next() }
fn k<E: En>(d: &Dv<E>) -> bool { d.am().take(1).all(|x| *x == 0) }
fn main() {}
