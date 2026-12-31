trait Trait<'t> {} impl<'t> Trait<'t> for () {}
fn foo<'x, 'y>() -> impl Trait<'x> + Trait<'y> {}
fn wants<'x, T: Trait<'x>>(_: T) {}
fn bar<'x, 'y>() { wants::<'y, _>(foo::<'x, 'y>()); }
