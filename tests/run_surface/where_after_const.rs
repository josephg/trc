// A `where` behind a constant in braces in the header.
use std::marker::PhantomData;
pub const V: i128 = -2; const fn h(n: &str) -> i128 { n.len() as i128 }
trait Tag<C> { type Tag; } trait HF<C, F, const VI: i128, const ID: i128>: Tag<C> { type Type: ?Sized; fn get(&self) -> &Self::Type; }
trait Cast<S: ?Sized, D: ?Sized> { fn c(s: &S) -> &D; }
struct Proj<C, F, const VI: i128, const ID: i128>(PhantomData<(C, F)>);
impl<T: ?Sized, C, F, const ID: i128> Cast<T, T::Type> for Proj<C, F, { crate::V }, ID> where T: HF<C, F, { crate::V }, ID> { fn c(s: &T) -> &T::Type { s.get() } }
struct A(u8, String); struct Me; impl Tag<Me> for A { type Tag = (); } impl HF<Me, u8, { V }, { h("a") }> for A { type Type = str; fn get(&self) -> &str { &self.1 } }
fn main() { println!("{}", <Proj<Me, u8, { V }, 1> as Cast<A, str>>::c(&A(1, "yes".into()))); let _ = A(1, String::new()).0; }
