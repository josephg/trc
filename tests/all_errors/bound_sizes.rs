// The arguments of traits in bounds need a size, unless the trait says `?Sized`.
trait P<T> {}
trait B2 where Self: P<Self> {}
trait B3 { fn f(x: &dyn Fn(Self)); fn g(x: Option<Self>); fn h() -> Vec<Self>; fn i(self); fn j(x: Self); fn k(self) -> Self; }
trait B4: P<Self> {}
trait B6 { type A; fn f() -> Self::A where Self::A: P<Self>; }
trait B7 { fn f<T: P<Self>>(); fn g<T: P<Self>>() where Self: Sized; fn h<T: P<[u8]>>(); }
trait B8<T: P<str>> {}
impl<T: P<str>> Q for T {}
trait Q {}
struct S<T>(T);
impl<T: P<str>> S<T> {}
impl<T: ?Sized> Q for S<Box<T>> where u8: P<T> {}
impl<T: ?Sized> S<Box<T>> where u8: P<T> {}
struct U<T: ?Sized>(T);
trait A { type B: ?Sized; }
fn f<T: A>() where u8: P<T::B> {}
fn g<T: A>() where u8: P<T::B>, T::B: Sized {}
fn h<T: A>() where u8: P<U<T::B>> {}
fn i<T: A>() where u8: P<(u8, T::B)> {}
fn j<T: A>() where u8: P<Vec<T::B>> {}
struct V<T: A>(T) where u8: P<T::B>;
fn k<F: Fn(str)>() {}
fn l(x: impl P<str>) -> impl P<str> { x }
trait H { type A: P<str> where Self: Sized; }
fn main() {}
