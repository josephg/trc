// The bounds of an inherent impl decide if its method is there; else the next step of Deref has it.
use std::{marker::PhantomData, ops::Deref};
struct First<C, V>(Second, PhantomData<(C, V)>);
struct Second;
impl<C, V> Deref for First<C, V> { type Target = Second; fn deref(&self) -> &Second { &self.0 } }
trait Class { type Base; }
struct Init<T>(T);
trait Into2<T: Class>: Sized { fn conv(self) -> Init<T>; }
impl<T: Class> Into2<T> for Init<T> { fn conv(self) -> Init<T> { self } }
impl<T: Class> Into2<T> for T where T::Base: Copy { fn conv(self) -> Init<T> { Init(self) } }
impl<C: Class, V: Into2<C>> First<C, V> { fn resolve(&self, v: V) -> Init<C> { v.conv() } }
impl Second { fn resolve<V>(&self, v: V) -> V { v } }
fn first<C, V>(_: &V) -> First<C, V> { First(Second, PhantomData) }
struct A; struct B; struct Py<T>(PhantomData<T>);
impl Class for A { type Base = u8; }
impl Class for B { type Base = u8; }
fn name<T>(_: &T) -> &'static str { std::any::type_name::<T>() }
fn main() {
    let r = B; let t = first::<A, _>(&r); println!("{}", name(&t.resolve(r)));
    let r = A; let t = first::<A, _>(&r); println!("{}", name(&t.resolve(r)));
    let r = Init(A); let t = first::<A, _>(&r); println!("{}", name(&t.resolve(r)));
    let r = Py::<A>(PhantomData); let t = first::<A, _>(&r); println!("{}", name(&t.resolve(r)));
}
