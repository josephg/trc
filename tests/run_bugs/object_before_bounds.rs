// The methods of a `dyn Trait` go before those of other traits, and an impl does not fit if `P: Deref<Target = A>` tells an `A` that has not the trait asked for.
use std::{ops::Deref, sync::Arc};
trait Dyn<T> { fn load(&self) -> Box<T>; }
trait Access<T> { type G: Deref<Target = T>; fn load(&self) -> Self::G; }
impl<T, A: Access<T> + ?Sized, P: Deref<Target = A>> Access<T> for P { type G = A::G; fn load(&self) -> A::G { (**self).load() } }
impl<T> Access<T> for dyn Dyn<T> + '_ { type G = Box<T>; fn load(&self) -> Box<T> { self.load() } }
impl<T, A: Access<T>> Dyn<T> for A where A::G: 'static, T: Clone { fn load(&self) -> Box<T> { Box::new(Access::load(self).deref().clone()) } }
struct C<D>(D);
impl<T, D: Deref> Access<T> for C<D> where D::Target: Dyn<T> { type G = Box<T>; fn load(&self) -> Self::G { self.0.load() } }
struct K(u8);
impl Access<u8> for K { type G = Box<u8>; fn load(&self) -> Box<u8> { Box::new(self.0) } }
fn main() { let a: Arc<dyn Dyn<u8>> = Arc::new(K(4)); println!("{}", Access::<u8>::load(&C(a))); }
