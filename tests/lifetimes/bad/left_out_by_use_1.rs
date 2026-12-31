trait Foo { fn all<'s: 's>(&'s self) -> impl Sized; }
fn st(_: impl Sized + 'static) {}
fn a<'s, T: Foo + 'static>(x: &'s T) { st(x.all()); }
