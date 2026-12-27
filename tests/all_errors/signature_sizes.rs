// The types in signatures: what the bounds say has no size, and `?Sized` parameters of the impl around.
use std::ops::Deref;
struct S<T>(T);
struct U<T: ?Sized>(Box<T>);
trait H {
    fn i<T: Deref<Target = str>>(_: S<T::Target>);
    fn j<T: Deref<Target = str>>(_: U<T::Target>);
}
fn by_value<T: Deref<Target = str>>(x: T::Target) {}
struct R<T: Deref<Target = str>>(T, S<T::Target>);
impl<T: ?Sized> U<T> {
    fn argument(&self, x: u8, y: S<T>) {}
    fn result(&self) -> S<T> {
        loop {}
    }
    fn fine(&self, y: S<&T>) -> U<T> {
        loop {}
    }
    fn asks(&self, y: S<T>)
    where
        T: Sized,
    {
    }
}
fn main() {}
