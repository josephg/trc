trait Foo { fn one<'s: 's, 't: 't>(&'s self, x: &'t u8) -> impl Sized + use<'t, Self>; }
fn outlives<'a>(_: impl Sized + 'a) {}
fn b<'s, 't, T: Foo + 'static>(x: &'s T, y: &'t u8) { outlives::<'s>(x.one(y)); }
