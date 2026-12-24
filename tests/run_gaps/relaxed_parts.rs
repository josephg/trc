// `?Sized` parameters where a size is not needed, or is known all the same.
use std::marker::PhantomData;
struct S<T: ?Sized>(PhantomData<T>, *const T, Box<T>, Option<Box<T>>, std::cell::RefCell<T>);
trait Q<D: ?Sized> { const A: PhantomData<D>;
fn f(d: D) where D: Sized;
fn g(d: &D, e: D);
fn h() -> Option<D> where D: Sized;
} struct A<T: ?Sized + Clone>(Option<T>);
struct B<T: ?Sized>(Option<T>, u8) where T: Sized;
trait P { type O: ?Sized;
type R;
} impl<T: ?Sized> P for Box<T> { type O = T;
type R = Box<T>;
} impl<T: ?Sized + Clone> P for *const T { type O = T;
type R = T;
} fn main() {}
