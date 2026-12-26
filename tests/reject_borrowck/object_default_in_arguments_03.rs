// lifetime
pub trait In {} pub struct Rf<'a, T: 'a + ?Sized>(&'a T); pub struct Nr<T: ?Sized>(Box<T>); pub trait Oa<'a, T: 'a + ?Sized> { type Ty; } impl<'a, T: 'a + ?Sized> Oa<'a, T> for () { type Ty = &'a T; } pub trait Ob<T: ?Sized> { type Ty; } impl<T: ?Sized> Ob<T> for () { type Ty = Box<T>; } pub trait Oc<'a, T: ?Sized> { type Ty; } impl<'a, T: 'a + ?Sized> Oc<'a, T> for () { type Ty = &'a T; } pub type Al<'a, T> = <() as Oa<'a, T>>::Ty;
fn b<'r, T: Oa<'r, dyn In>>() {} fn a<'r, T: Oa<'r, dyn In + 'static>>() { b::<'r, T>() } //~ ERROR
fn main() {}
