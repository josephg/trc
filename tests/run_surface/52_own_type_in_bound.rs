// The type a bound of a trait ends with may name an associated type of that trait.
trait Fn0: Fn(i32) -> Self::Out { type Out; }
impl<T, F: Fn(i32) -> T> Fn0 for F { type Out = T; }
fn use0<F: Fn0>(f: F) -> F::Out { f(1) }
trait Tr: Iterator<Item = Self::X> { type X; }
trait Q: Into<Self::Y> { type Y; }
struct S; impl From<S> for u8 { fn from(_: S) -> u8 { 3 } } impl Q for S { type Y = u8; }
fn q<T: Q>(t: T) -> T::Y { t.into() }
fn main() { assert!(use0(|x| x + 1) == 2); assert!(q(S) == 3); }
