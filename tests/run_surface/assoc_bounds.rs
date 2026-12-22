// Bounds on associated types where a trait is named: `Iterator<Item: Copy>`.
trait Sum: Iterator<Item: Into<u64>> { fn total(self) -> u64 where Self: Sized { let mut n = 0; for x in self { n += x.into(); } n } }
impl<I: Iterator<Item: Into<u64>>> Sum for I {}
trait More: Sum {}
impl More for std::array::IntoIter<u8, 2> {}
// What a supertrait says of its types holds for all that have the trait.
fn implied<X: More>(x: X) -> u64 { let mut n = 0; for i in x { n += i.into(); } n }
fn param<I: Iterator<Item: Copy + Into<u64>>>(i: I) -> u64 { let mut n = 0; for x in i { let y = x; n += x.into() + y.into(); } n }
fn nested<I>(i: I) -> u64 where I: Iterator<Item: IntoIterator<Item: Into<u64>>> { let mut n = 0; for x in i { for y in x { n += y.into(); } } n }
fn anon(i: impl Iterator<Item: Into<u64>>) -> u64 { let mut n = 0; for x in i { n += x.into(); } n }
fn result() -> impl Iterator<Item: Into<u64> + Copy> { [1u8, 2].into_iter() }
fn between<A, B, I: Iterator<Item: PartialEq<B>>>(i: I, b: B) -> usize { let mut n = 0; for x in i { if x == b { n += 1; } } n }
trait Has { type I: Iterator<Item: Into<u64>>; fn i(&self) -> Self::I; }
struct S;
impl Has for S { type I = std::array::IntoIter<u8, 2>; fn i(&self) -> Self::I { [1u8, 2].into_iter() } }
fn of<X: Has>(x: X) -> u64 { let mut n = 0; for i in x.i() { n += i.into(); } n }
trait Arg<T> { type X; }
trait Both<U>: Arg<U, X: Copy> { fn both(&self, x: Self::X) -> (Self::X, Self::X) { (x, x) } }
impl Arg<u8> for u8 { type X = u16; }
impl Both<u8> for u8 {}
trait Lend { type Item<T> where Self: Sized; }
impl Lend for u8 { type Item<T> = T; }
fn own<I: Lend<Item<u8>: Copy>>(_: I) -> u64 { 4 }
struct Hold<U: IntoIterator>(U::IntoIter);
impl<U> Clone for Hold<U> where U: Clone + IntoIterator<IntoIter: Clone> { fn clone(&self) -> Self { Hold(self.0.clone()) } }
enum Two<I: Iterator<Item: Copy>> { #[allow(unused)] A(I), B(I::Item) }
// `U` is known only through a bound, and the associated type is one of `U`.
struct Flat<I: Iterator<Item: IntoIterator>> { i: I, front: Option<<I::Item as IntoIterator>::IntoIter> }
impl<I, U> Iterator for Flat<I> where I: Iterator<Item: IntoIterator<IntoIter = U, Item = U::Item>>, U: Iterator {
    type Item = U::Item;
    fn next(&mut self) -> Option<U::Item> {
        loop {
            if let Some(f) = &mut self.front { if let Some(x) = f.next() { return Some(x); } }
            match self.i.next() { Some(x) => self.front = Some(x.into_iter()), None => return None }
        }
    }
}
fn main() {
    let a = [1u8, 2];
    assert!(a.into_iter().total() == 3 && implied(a.into_iter()) == 3 && param(a.into_iter()) == 6);
    assert!(nested([a, a].into_iter()) == 6 && anon(a.into_iter()) == 3 && of(S) == 3 && own(1u8) == 4);
    let mut n = 0u64;
    for x in result() { let y = x; n += x.into() + y.into(); }
    assert!(n == 6 && 1u8.both(3).1 == 3);
    assert!(between::<(), _, _>([1u8, 2, 1].into_iter(), 1u8) == 2);
    assert!(Hold::<[u8; 2]>(a.into_iter()).clone().0.next().unwrap() == 1);
    if let Two::<std::array::IntoIter<u8, 1>>::B(x) = Two::B(3) { let y = x; assert!(x + y == 6); }
    let mut f = Flat { i: [[1u8, 2], [3, 4]].into_iter(), front: None };
    let mut n = 0u32;
    while let Some(x) = f.next() { n = n * 10 + x as u32; }
    assert!(n == 1234);
}
