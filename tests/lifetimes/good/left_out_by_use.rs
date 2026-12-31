struct Invariant<T>(*mut T);
trait Foo { fn hello<'s: 's>(&'s self) -> Invariant<impl Sized + use<Self>>; fn all<'s: 's>(&'s self) -> Invariant<impl Sized>; fn one<'s: 's, 't: 't>(&'s self, x: &'t u8) -> impl Sized + use<'t, Self>; }
fn st(_: impl Sized + 'static) {}
fn outlives<'a>(_: impl Sized + 'a) {}
fn a<'s, T: Foo + 'static>(x: &'s T) { st(x.hello()); }
fn b<'s, 't, T: Foo + 'static>(x: &'s T, y: &'t u8) { outlives::<'t>(x.one(y)); }
