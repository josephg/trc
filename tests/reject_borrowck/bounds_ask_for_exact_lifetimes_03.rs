// lifetime
pub trait In {} pub trait Ob<T: ?Sized> {} pub trait Oc<'a, T: ?Sized> {}
fn b<T: Ob<dyn In>>() {} fn a<'r, T: Ob<dyn In + 'r>>() { b::<T>() } //~ ERROR
fn main() {}
