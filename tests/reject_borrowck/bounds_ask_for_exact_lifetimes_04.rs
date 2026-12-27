// lifetime
pub trait In {} pub trait Ob<T: ?Sized> {} pub trait Oc<'a, T: ?Sized> {}
fn b<'r, T: Oc<'r, u8>>() {} fn a<'r, T: Oc<'static, u8>>() { b::<'r, T>() } //~ ERROR
fn main() {}
