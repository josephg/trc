// Bounds on the own parameters of an associated type tell what `T::Item` is.
trait Make {
    type Out<T: Iterator>: From<Vec<T::Item>>;
    type Both<T: Iterator, U: From<T::Item>>;
    type Inner<T: Iterator<Item: Iterator>>;
    type Listed<T: Iterator> where T::Item: Copy;
    type Byte<T: Iterator<Item = u8>>;
}
struct M;
impl Make for M {
    type Out<T: Iterator> = Box<[T::Item]>;
    type Both<T: Iterator, U: From<T::Item>> = (T, U);
    type Inner<T: Iterator<Item: Iterator>> = <T::Item as Iterator>::Item;
    type Listed<T: Iterator> = Vec<T::Item> where T::Item: Copy;
    type Byte<T: Iterator<Item = u8>> = T::Item;
}
// The parameters of a fn with `impl Trait` in its result may have no size.
trait Give {
    fn give<R: ?Sized>(&self, r: &R) -> impl Copy { size_of_val(r) as u8 }
    fn take<R: ?Sized>(&self, r: &R) -> impl Into<u64>;
}
impl Give for M {
    fn take<R: ?Sized>(&self, r: &R) -> impl Into<u64> { size_of_val(r) as u32 }
}
// Not looked at under a `for` whose lifetime is in the argument.
trait Second { type Item<T>; }
struct Later<X: Second>(for<'s> fn(&'s X::Item<dyn Send + 's>));
type Bytes = std::vec::IntoIter<u8>;
// What an alias stands for is only looked at where it is used.
type Never<X> = <X as Make>::Out<str>;
fn main() {
    let a: <M as Make>::Out<Bytes> = vec![1u8, 2].into();
    let b: <M as Make>::Both<Bytes, u32> = (vec![3u8].into_iter(), 4);
    let c: <M as Make>::Inner<std::vec::IntoIter<Bytes>> = 5u8;
    let d: <M as Make>::Listed<Bytes> = vec![6];
    let e: <M as Make>::Byte<Bytes> = 7;
    assert_eq!((a.len(), b.1, c, d[0], e), (2, 4, 5, 6, 7));
    let _ = M.give("abc");
    assert_eq!(M.take("abc").into(), 3);
}
