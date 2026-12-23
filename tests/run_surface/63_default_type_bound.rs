// The bounds of an associated type hold for what is behind a `default` as well.
#![feature(specialization)]
trait B<T> { fn b(&self) -> u8; }
impl B<u8> for () { fn b(&self) -> u8 { 1 } }
impl<T> B<T> for Option<T> { fn b(&self) -> u8 { 2 } }
trait A: Sized { type D: B<u8> + Default; type I: Iterator<Item = u8>; type O: B<Self>; }
impl<T> A for T { default type D = (); default type I = std::ops::Range<u8>; default type O = Option<T>; }
impl A for u16 { type D = Option<u8>; type I = std::ops::RangeInclusive<u8>; type O = Option<u16>; }
fn f<T: A>(_: T) -> u8 { T::D::default().b() }
fn main() { assert!(f(1u8) == 1 && f(1u16) == 2); }
