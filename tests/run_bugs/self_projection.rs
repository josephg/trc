// The type of an impl may be written with an associated type.
use std::marker::PhantomData;
struct Foo;
struct Bar<A> { a: PhantomData<A> }
trait Fooifier { type Assoc; }
impl Fooifier for Foo { type Assoc = Foo; }
trait Barifier<H> { fn barify(&self) -> i32; fn make() -> Self; }
impl<H> Barifier<H> for Bar<H> { fn barify(&self) -> i32 { 4 } fn make() -> Self { Bar { a: PhantomData } } }
impl Bar<<Foo as Fooifier>::Assoc> { fn go() -> i32 { let s = <Self as Barifier<<Foo as Fooifier>::Assoc>>::make(); s.me() + <Self as Barifier<Foo>>::barify(&s) } fn me(self: &Self) -> i32 { 1 } }
fn main() { println!("{}", Bar::<Foo>::go()); }
