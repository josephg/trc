trait X<'a> { type F: FnOnce(&i32) -> &'a i32; fn m(&self) -> Self::F; }
trait Y { type F: Fn(&i32) -> &i32; fn m(&self) -> Self::F; }
trait G { type I<'a>; fn i(&self) -> Self::I<'_>; fn r<'l: 's, 's>(i: Self::I<'l>) -> Self::I<'s>; }
struct W<'a, A: G>(A::I<'a>);
trait Mi { type A; }
impl<T> Mi for T { type A = T; }
impl<'a, A: G> G for W<'a, A> { type I<'b> = (); fn i(&self) -> Self::I<'_> {} fn r<'l: 's, 's>(i: Self::I<'l>) -> Self::I<'s> { i } }
fn is<T: 'static>() {}
fn a<T: for<'r> X<'r> + ?Sized>() { None::<T::F>.map(|f| f(&0)); }
fn b<'a, T: X<'a>>(t: T) -> &'a i32 { t.m()(&0) }
fn d<T: Y>(t: T, x: &i32) -> &i32 { t.m()(x) }
fn f<'a, T: X<'a>>(x: T::F) -> &'a i32 { x(&0) }
fn g<T: Y>(o: Option<T::F>, x: &i32) -> Option<&i32> { o.map(|f| f(x)) }
fn main() {}
