// `Item<X> = Y` in a bound: `X` has to be what the associated type asks for, wherever the bound is.
trait M { type U<A: Copy>; type P<A> where A: Clone; }
struct No;
struct W<A>(A);
fn anonymous(_: impl M<U<String> = u8>) {} //~ ERROR
fn named<X: M<U<String> = u8>>(_: X) {} //~ ERROR
fn behind<X>(_: X) where X: M<U<String> = u8> {} //~ ERROR
fn parameter<X: M<U<A> = u8>, A>(_: X, _: A) {} //~ ERROR
fn by_where<X: M<P<No> = u8>>(_: X) {} //~ ERROR
struct S<X: M<U<String> = u8>>(X); //~ ERROR
trait Sub: M<U<String> = u8> {} //~ ERROR
trait K { type Q: M<U<String> = u8>; } //~ ERROR
impl<X: M<U<String> = u8>> W<X> { fn f(&self) {} } //~ ERROR
fn main() {}
