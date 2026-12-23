// A method whose return type names what is not there for this type is not seen: the call goes to what the type derefs to.
use std::ops::Deref;
enum Either<L, R> { L(L), R(R) }
impl<L, R> Either<L, R> {
    fn iter(&self) -> Either<<&L as IntoIterator>::IntoIter, <&R as IntoIterator>::IntoIter> where for<'a> &'a L: IntoIterator, for<'a> &'a R: IntoIterator {
        match self { Either::L(l) => Either::L(l.into_iter()), Either::R(r) => Either::R(r.into_iter()) }
    }
}
impl<L: Iterator, R: Iterator> Either<L, R> { fn total(self) -> usize { 100 + match self { Either::L(l) => l.count(), Either::R(r) => r.count() } } }
impl<L: Deref, R: Deref<Target = L::Target>> Deref for Either<L, R> {
    type Target = L::Target;
    fn deref(&self) -> &L::Target { match self { Either::L(l) => l, Either::R(r) => r } }
}
struct W<T>(T);
impl<T> W<T> { fn first(&self) -> Option<<&T as IntoIterator>::Item> where for<'a> &'a T: IntoIterator { (&self.0).into_iter().next() } fn len(&self) -> usize { 77 } }
impl<T: Deref> Deref for W<T> { type Target = T::Target; fn deref(&self) -> &T::Target { &self.0 } }
fn main() {
    let a: Either<Vec<u32>, &[u32]> = Either::L(vec![2, 3]);
    println!("{:?}", a.iter().rev().collect::<Vec<_>>());
    let b: Either<Vec<u32>, Vec<u8>> = Either::R(vec![1, 2, 3]);
    println!("{}", b.iter().total());
    let c: Either<Vec<u32>, &[u32]> = Either::R(&[4, 5][..]);
    let mut all = vec![1]; all.extend(a.iter()); all.extend(c.iter());
    println!("{all:?}");
    println!("{:?} {:?} {}", W(vec![7, 8]).first(), W(&[9u8, 1][..]).first(), W(&[9u8, 1][..]).len());
}
