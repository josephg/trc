// `?Sized` in heads of impls and in types of fns, where that is fine.
trait Tr<T: ?Sized> { fn f(&self) {}
}
impl<T: ?Sized> Tr<T> for () {}
trait U: Sized {}
impl<T: ?Sized> U for Box<T> {}
impl<T: ?Sized + Clone> U for *const T {}
trait V<T> {}
impl<T: ?Sized + Clone> V<T> for () {}
impl<T: ?Sized> V<Box<T>> for u8 {}
impl<T: ?Sized> V<*const T> for u16 where T: Send {}
struct P<T: ?Sized>(fn(T) -> T, fn(&T), Box<dyn Fn(&T)>); struct Q<T: ?Sized>(for<'a> fn(&'a Box<T>)); 
fn main() {}
