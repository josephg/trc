struct A<X>(X); trait Arr { type I; } impl<T, const N: usize> Arr for [T; N] { type I = T; } struct Er;
impl<T, X> TryFrom<&'_ [T]> for A<X> where T: Clone + Default, X: Arr<I = T> { type Error = Er; fn try_from(_: &[T]) -> Result<Self, Er> { Err(Er) } }
impl<X> From<X> for A<X> { fn from(x: X) -> Self { A(x) } }
fn main() { let a: Result<A<[u8; 3]>, Er> = A::try_from(&[1u8, 2][..]); println!("{} {}", a.is_err(), A::from([1u8, 2]).0[1]); }
