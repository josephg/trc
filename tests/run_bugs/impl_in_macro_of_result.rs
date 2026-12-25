// `impl` among the arguments of a macro in the result of a trait's fn is no `impl Trait` (async-std).
use std::future::Future;
macro_rules! ret { (impl Future<Output = $out:ty>, $fut:ty) => ($fut); }
trait Addrs { type Iter: Iterator<Item = u8>; fn addrs(&self) -> ret!(impl Future<Output = Self::Iter>, Ready<Self::Iter>); }
struct Ready<I>(I);
impl Addrs for u8 {
    type Iter = std::option::IntoIter<u8>;
    fn addrs(&self) -> ret!(impl Future<Output = Self::Iter>, Ready<Self::Iter>) { Ready(Some(*self).into_iter()) }
}
impl<T: Addrs + ?Sized> Addrs for &T {
    type Iter = T::Iter;
    fn addrs(&self) -> ret! { impl Future<Output = Self::Iter>, Ready<Self::Iter> } where { (**self).addrs() }
}
fn free(x: u8) -> ret![impl Future<Output = u8>, Vec<u8>] { vec![x] }
fn main() { println!("{} {:?}", (&&3u8).addrs().0.count(), free(4)); }
