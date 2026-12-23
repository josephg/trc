// No conflict with the `TryFrom` that `Into` gives: `&[T]` is no `Array`. The parameter of the impl of `From` is there twice, first as an open type.
use std::convert::TryFrom;
pub trait Array { type Item: Default; fn d() -> Self; } impl<T: Default + Copy, const N: usize> Array for [T; N] { type Item = T; fn d() -> Self { [T::default(); N] } }
pub struct V<A>(A); pub struct E;
impl<A: Array> From<A> for V<A> { fn from(a: A) -> Self { V(a) } }
impl<T, A> TryFrom<&'_ [T]> for V<A> where T: Clone + Default, A: Array<Item = T> { type Error = E; fn try_from(_: &[T]) -> Result<Self, E> { Ok(V(A::d())) } }
fn main() { let v: Result<V<[u8; 2]>, _> = V::try_from(&[1u8][..]); println!("{}", v.is_ok()); let w = V::from([1u8]); println!("{}", w.0[0]); }
