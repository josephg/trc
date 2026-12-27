// lifetime
pub trait In {} pub trait Ob<T: ?Sized> {} pub trait Oc<'a, T: ?Sized> {}
fn b<'r, T: Ob<&'r u8>>() {} fn a<'r, T: Ob<&'static u8>>() { b::<'r, T>() } //~ ERROR
fn main() {}
