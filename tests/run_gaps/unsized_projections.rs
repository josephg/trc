// Associated types with `?Sized` where a size is needed and something says that there is one.
use std::ops::Deref;
struct V<T>(fn(*mut T));
struct Q<T: ?Sized>(fn(*mut T));
trait Sz: Deref<Target: Sized> {}
trait H {
    type A: ?Sized;
    type B;
    fn f(_: &V<Self::A>) where Self::A: Sized;
    fn g(_: &Q<Self::A>);
    fn h(_: &V<Self::B>);
    fn i<T: Deref<Target = u8>>(_: V<T::Target>);
    fn j<T: Deref>(_: V<T::Target>) where T::Target: Copy;
}
trait All: Deref where Self::Target: Sized { fn all(_: V<Self::Target>) {} }
fn k<T: Sz>(_: V<T::Target>) {}
struct R<T: Deref>(V<T::Target>) where T::Target: Clone;
fn l<T: ToOwned + ?Sized>(_: V<T::Owned>) {}
impl Sz for &u8 {}
impl All for &u8 {}
fn main() {
    k::<&u8>(V(|_| ()));
    l::<str>(V(|_| ()));
    <&u8 as All>::all(V(|_| ()));
    let _ = R::<&u8>(V(|_| ()));
}
