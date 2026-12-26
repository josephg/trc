// lifetime
trait Li<I>: Iterator<Item = I> + DoubleEndedIterator + ExactSizeIterator {}
impl<I, T> Li<I> for T where T: Iterator<Item = I> + DoubleEndedIterator + ExactSizeIterator {}
trait Lb<'a, D>: Iterator<Item = D> + DoubleEndedIterator {}
impl<'a, D, T> Lb<'a, D> for T where T: Iterator<Item = D> + DoubleEndedIterator {}
trait En { fn it<D>(d: &[D]) -> impl Li<&D>; fn ib<D>(d: &[D]) -> impl Lb<'_, &D>; fn iw<D>(d: &[D]) -> impl Iterator<Item = &D>; }
struct Le;
impl En for Le { fn it<D>(d: &[D]) -> impl Li<&D> { d.iter() } fn ib<D>(d: &[D]) -> impl Lb<'_, &D> { d.iter() } fn iw<D>(d: &[D]) -> impl Iterator<Item = &D> { d.iter() } }
struct Dv<E>(Vec<u64>, std::marker::PhantomData<E>);
impl<E: En> Dv<E> { fn al(&self) -> impl Lb<'_, &u64> { E::ib(&self.0) } fn am(&self) -> impl Li<&u64> { E::it(&self.0) } }
fn d<E: En>(d: &[u8]) -> Option<&'static u8> { let mut i = E::ib(d); i.next() } //~ ERROR
fn main() {}
