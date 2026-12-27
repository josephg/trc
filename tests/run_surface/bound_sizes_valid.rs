// Arguments of traits in bounds that need no size, or have one.
trait P<T> {}
trait A { type B: ?Sized; }
trait C: A<B = str> {}
trait D<T: ?Sized>: PartialEq<T> + AsRef<Self::X> where Box<T>: P<Box<T>> { type X: ?Sized + PartialEq<str> + PartialOrd<Self::X>; }
trait E: P<Box<Self>> { type Y: P<Box<Self>> + P<Self::Y>; fn f<T: P<Box<Self>>>(&self); fn g<T: P<Self>>(&self) where Self: Sized; }
trait F: Sized { fn f<T: P<Self> + Into<Self>>(&self); }
trait G<T>: P<T> {}
fn f<T: A + ?Sized>(x: &T) where u8: P<Box<T::B>>, str: PartialEq<T::B>, T: PartialEq<T> {}
fn g<T: A>() where T::B: Copy, u8: P<T::B> {}
fn h<T: ?Sized + Sized>() where u8: P<T> {}
fn i<T: ?Sized + Clone>() where u8: P<T> {}
fn j<T: ?Sized>(f: impl Fn(&T) -> T::B) where T: A<B = u8>, u8: P<T::B> {}
trait W { type A: P<Self> where Self: Sized; type B<U: ?Sized>: P<Box<U>>; }
trait X<'a, 'b> {}
struct Y<T: for<'a> Fn(&'a T, dyn for<'b> X<'a, 'b>) -> u8>(T);
fn main() {
    println!("{}", [1u8, 2].len());
}
