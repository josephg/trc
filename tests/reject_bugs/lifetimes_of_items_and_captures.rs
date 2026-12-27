// Lifetimes in `use<..>`, and the number of those of an associated type.
trait F { type A<'a>; type B<'a, U>; type N<'a, const N: usize>; type Two<'a, 'b>; type Of<U>; }
fn elided() -> impl Sized + use<'_> {} //~ ERROR
fn which(x: &u8, y: &u8) -> impl Sized + use<'_> {} //~ ERROR
fn unknown() -> impl Sized + use<'missing> {} //~ ERROR
fn parameter<T: F>(x: &T::B<u8>) {} //~ ERROR
fn one_of_two<'x, T: F>(x: T::Two<'x>) {} //~ ERROR
fn too_many<'x, T: F>(x: T::Of<'x, u8>) {} //~ ERROR
fn main() {}
