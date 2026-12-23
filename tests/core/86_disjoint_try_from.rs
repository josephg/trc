// From crates.io: disjoint try from.
trait A { type Item; } impl<T, const N: usize> A for [T; N] { type Item = T; } struct V<X: A>(Option<X>);
impl<T: Clone + Default, X: A<Item = T>> TryFrom<&'_ [T]> for V<X> { type Error = i32; fn try_from(t: &[T]) -> Result<Self, i32> { Err(t.len() as i32) } }
impl<X: A> From<X> for V<X> { fn from(x: X) -> Self { V(Some(x)) } }
fn main() { println!("{:?} {}", V::<[u8; 2]>::try_from(&[1u8][..]).err(), V::from([1]).0.is_some()); }
