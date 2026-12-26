// `Some` takes a `T`, which is one type: not a reference with any lifetime. So of these impls only the first is for it,
// and that tells `Args` (rune).
use std::marker::PhantomData;
trait Function<Args> {
    type Return;
    fn describe(&self) -> &'static str;
}
trait Value {}
impl Value for u8 {}
impl Value for i8 {}
struct Ref<T: ?Sized>(PhantomData<T>);
impl<F: Fn(A) -> U, U, A: Value> Function<(A,)> for F {
    type Return = U;
    fn describe(&self) -> &'static str {
        "by value"
    }
}
impl<F: Fn(&A) -> U, U, A: ?Sized> Function<(Ref<A>,)> for F {
    type Return = U;
    fn describe(&self) -> &'static str {
        "by reference"
    }
}
struct Constructor<T>(PhantomData<T>);
impl<T> Constructor<T> {
    fn set<F: Function<Args, Return = T>, Args>(&self, f: F) -> &'static str {
        f.describe()
    }
}
fn length(x: &str) -> usize {
    x.len()
}
fn main() {
    println!("{}", Constructor::<Option<u8>>(PhantomData).set(Some));
    println!("{}", Constructor::<Result<u8, i8>>(PhantomData).set(Err));
    println!("{}", Constructor::<usize>(PhantomData).set(length));
}
