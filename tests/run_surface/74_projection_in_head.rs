// An impl whose head has an associated type is no candidate if that is another type.
pub trait Offset<S = Self> { fn offset_from(&self, start: &S) -> usize; }
pub trait Stream: Offset<<Self as Stream>::Checkpoint> { type Checkpoint: Offset + Clone; fn checkpoint(&self) -> Self::Checkpoint; }
#[derive(Clone)] pub struct C<T, S>(T, std::marker::PhantomData<S>);
impl<I: Offset, S> Offset for C<I, S> { fn offset_from(&self, s: &Self) -> usize { self.0.offset_from(&s.0) } }
impl<'a, T: Clone> Stream for &'a [T] { type Checkpoint = C<Self, Self>; fn checkpoint(&self) -> Self::Checkpoint { C(self, std::marker::PhantomData) } }
impl<T> Offset for &[T] { fn offset_from(&self, s: &Self) -> usize { (self.as_ptr() as usize - s.as_ptr() as usize) / size_of::<T>() } }
impl<'a, T: Clone> Offset<<&'a [T] as Stream>::Checkpoint> for &'a [T] { fn offset_from(&self, other: &<&'a [T] as Stream>::Checkpoint) -> usize { self.checkpoint().offset_from(other) } }
fn main() { let a = [1u16, 2, 3]; let s = &a[..]; let c = s.checkpoint(); println!("{}", (&s[2..]).offset_from(&c)); }
