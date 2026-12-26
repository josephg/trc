// E0521
pub trait In {} pub trait Ob<T: ?Sized> {} pub trait Oc<'a, T: ?Sized> {}
fn b<'r, T: Ob<&'r u8>>(x: &'r u8) {} fn a<'r, T: Ob<&'static u8>>(x: &'r u8) { b::<T>(x) } //~ ERROR
fn main() {}
