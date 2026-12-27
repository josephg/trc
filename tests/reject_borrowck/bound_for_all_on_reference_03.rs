// E0308
pub trait Ou<'t> {} impl<'t, T> Ou<'t> for T where T: 't {} pub trait Rf { type As; } impl<'a, T: 'a> Rf for &'a T { type As = &'a (); } pub trait Rg { type As; } impl<'a> Rg for &'a u8 { type As = &'static (); } pub trait Rh { type As; } impl<'a, 'b> Rh for (&'a u8, &'b u8) { type As = &'b (); } fn h1<G>(_: G) where for<'a> G: Ou<'a> {} fn h2<T>(_: &'_ T) where for<'a> &'a T: Rf<As = &'a ()> {} fn h3<T>(_: &'_ T) where for<'a> &'a T: Rg<As = &'a ()> {} fn h4<'b, T>(_: &'b T) where for<'a> (&'a T, &'b T): Rh<As = &'b ()> {} fn h5<'b, T>(_: &'b T) where for<'a> (&'b T, &'a T): Rh<As = &'b ()> {}
fn a() { let l = 0u8; h3(&l); } //~ ERROR
fn main() {}
