// A constant that needs 300 others of the same impl, which `recursion_limit` allows.
#![recursion_limit = "400"]
use std::marker::PhantomData;
struct Z;
struct S<T>(PhantomData<T>);
trait Num { const N: u32; }
impl Num for Z { const N: u32 = 0; }
impl<T: Num> Num for S<T> { const N: u32 = T::N + 1; }
type A<T> = S<S<S<S<S<S<S<S<S<S<T>>>>>>>>>>;
type B<T> = A<A<A<A<A<A<A<A<A<A<T>>>>>>>>>>;
fn main() { println!("{}", B::<B<B<Z>>>::N); }
