// `==` of a slice and an array without elements beside more impls.
use std::fmt::Debug;
trait Size { type Arr<T>: AsRef<[T]>; } struct U1; struct U2; impl Size for U1 { type Arr<T> = [T; 1]; } impl Size for U2 { type Arr<T> = [T; 2]; }
struct A<T, U: Size>(U::Arr<T>);
impl<T: Debug, U: Size> Debug for A<T, U> { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { self.0.as_ref().fmt(f) } }
impl<T: PartialEq, U: Size> PartialEq for A<T, U> { fn eq(&self, o: &Self) -> bool { self.0.as_ref() == o.0.as_ref() } }
impl<T: PartialEq, U: Size<Arr<T> = [T; N]>, const N: usize> PartialEq<[T; N]> for A<T, U> { fn eq(&self, o: &[T; N]) -> bool { self.0 == *o } }
impl<T: PartialEq, U: Size<Arr<T> = [T; N]>, const N: usize> PartialEq<A<T, U>> for [T; N] { fn eq(&self, o: &A<T, U>) -> bool { *self == o.0 } }
impl<T, U: Size> A<T, U> { fn chunks(b: &[T]) -> (&[Self], &[T]) { (&[], b) } }
fn main() {
    type B = A<u8, U2>;
    let (a, r) = B::chunks(&[1]); assert!(a.is_empty()); assert_eq!(r, &[1]);
    let (a, r) = B::chunks(&[]); assert_eq!(r, &[]);
    let r: &[u8] = &[]; assert_eq!(r, &[]); assert!(r == &[]); assert!(*r == []);
    println!("{:?} {}", A::<u8, U1>([3]), A::<u8, U2>([1, 2]) == [1, 2]);
}
